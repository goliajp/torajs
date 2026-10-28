//! Where a slot's values can go: the reads of every name, the call each
//! read is the callee of, and the names whose binding something other
//! than its declaration can change.
//!
//! A lifted closure is read through its `Expr::Closure`, never as an
//! ident, so that literal counts as one read of the lifted function:
//! a read that is no callee. A literal that is nothing but the
//! initializer of a `const` reads as that const instead.

mod members;

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::super::push_child_stmts;
use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};

pub(super) struct Flow {
    /// every `Ident` read, by name
    reads: HashMap<String, Vec<ExprId>>,
    /// the call whose callee is this expression
    call_of: HashMap<ExprId, ExprId>,
    /// names an assignment or update writes
    written: HashSet<String>,
    /// names a closure env carries: read through the env, not as an ident
    captured: HashSet<String>,
    /// the `const` a closure literal initializes, when the program
    /// holds that literal nowhere else
    init_of: HashMap<ExprId, String>,
    /// names something other than a top-level function declaration
    /// binds: a by-name read of one may reach that binding instead
    local: HashSet<String>,
    /// the property names the program reads by member, built on the
    /// first ask
    members: OnceCell<HashSet<String>>,
}

impl Flow {
    pub(super) fn collect(ast: &Ast) -> Self {
        let mut flow = Flow {
            reads: HashMap::new(),
            call_of: HashMap::new(),
            written: HashSet::new(),
            captured: HashSet::new(),
            init_of: HashMap::new(),
            local: local_names(ast),
            members: OnceCell::new(),
        };
        let mut held: HashMap<ExprId, usize> = HashMap::new();
        let mut count = |c: ExprId| {
            if matches!(ast.get_expr(c), Expr::Closure { .. }) {
                *held.entry(c).or_default() += 1;
            }
        };
        for i in 0..ast.exprs.len() {
            visit_expr_children(ast, ExprId(i as u32), &mut count);
        }
        let mut consts: Vec<(ExprId, &String)> = Vec::new();
        let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
        for s in &ast.stmts {
            visit_stmt_exprs(s, &mut count);
        }
        while let Some(s) = stack.pop() {
            match s {
                Stmt::FnDecl { params, body, .. } => {
                    for d in params.iter().filter_map(|p| p.default) {
                        count(d);
                    }
                    for b in body {
                        visit_stmt_exprs(b, &mut count);
                    }
                }
                Stmt::LetDecl {
                    mutable: false,
                    name,
                    init,
                    ..
                } => consts.push((*init, name)),
                _ => {}
            }
            push_child_stmts(s, &mut stack);
        }
        for (init, name) in consts {
            if held.get(&init) == Some(&1) {
                flow.init_of.insert(init, name.clone());
            }
        }
        for (i, e) in ast.exprs.iter().enumerate() {
            let id = ExprId(i as u32);
            match e {
                Expr::Ident(n) => flow.reads.entry(n.clone()).or_default().push(id),
                Expr::Call { callee, .. } => {
                    flow.call_of.insert(*callee, id);
                }
                Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                    if let Expr::Ident(n) = ast.get_expr(*target) {
                        flow.written.insert(n.clone());
                    }
                }
                Expr::Closure {
                    fn_name, captures, ..
                } => {
                    flow.reads.entry(fn_name.clone()).or_default().push(id);
                    flow.captured.extend(captures.iter().cloned());
                }
                _ => {}
            }
        }
        flow
    }

    fn reads(&self, n: &str) -> &[ExprId] {
        self.reads.get(n).map_or(&[], Vec::as_slice)
    }

    /// The calls of `f` when every read of `f` is the callee of one: a
    /// name read anywhere else may be called through an alias this pass
    /// does not see. Imports are spliced in before this pass and a
    /// namespace object reads each export as an ident, so an export
    /// handed to another module counts as such a read.
    pub(super) fn calls_of(&self, f: &str) -> Option<Vec<ExprId>> {
        let rs = self.reads(f);
        if rs.is_empty() {
            return None;
        }
        rs.iter().map(|e| self.call_of.get(e).copied()).collect()
    }

    /// How many calls apply `e` in a row: `m(a)(b)` applies `m` twice.
    fn applied(&self, mut e: ExprId) -> usize {
        let mut n = 0;
        while let Some(c) = self.call_of.get(&e) {
            n += 1;
            e = *c;
        }
        n
    }

    /// Every read of `n` is applied at least `depth` times in a row, so
    /// neither its value nor any function value it returns lands
    /// anywhere but in those calls.
    pub(super) fn only_called(&self, n: &str, depth: usize) -> bool {
        !self.captured.contains(n) && self.reads(n).iter().all(|e| self.applied(*e) >= depth)
    }

    /// The return of `f` lands nowhere but in calls applying it `depth`
    /// times in a row: `f` is read at all (a function never read by
    /// name, like a class method, is reached some way this pass does
    /// not see), and each read either applies it that deep or is the
    /// literal initializing a `const` every read of which does.
    ///
    /// One read short of that counts too, for a `() => F` return: what
    /// `f()()` hands out is the innermost function, and every place
    /// that value lands reads it by its repr once the call is keyed by
    /// [`super::applied_key`]. That key names exactly one call of what
    /// `f` returns, so a deeper return (`() => () => F`, read as
    /// `f()()()`) has no key for its innermost value and stays as is.
    pub(super) fn ret_closed(&self, f: &str, depth: usize) -> bool {
        let keyed = depth == 3 && self.top_level(f);
        let rs = self.reads(f);
        !rs.is_empty()
            && !self.captured.contains(f)
            && rs.iter().all(|e| match self.init_of.get(e) {
                Some(c) => self.only_called(c, depth),
                None => self.applied(*e) >= depth || (keyed && self.applied(*e) == 2),
            })
    }

    /// Every use of `f` is a by-name read. A class method `__cm_<C>__<m>`
    /// is so while no member read and no dispatch entry names `m`; any
    /// other entry the class desugar mints is reached unseen.
    pub(super) fn uses_seen(&self, ast: &Ast, f: &str) -> bool {
        if !crate::check_method_name::is_class_method_name(f) {
            return true;
        }
        let Some(m) = members::method_of(f) else {
            return false;
        };
        let members = self.members.get_or_init(|| members::member_names(ast));
        !members.contains(m) && self.reads(&format!("__dispatch_{m}")).is_empty()
    }

    /// A by-name read of `f` reaches the top-level function `f`: no
    /// parameter, local binding or nested declaration anywhere shares
    /// the name, and no assignment rebinds it (`f = g`).
    pub(super) fn top_level(&self, f: &str) -> bool {
        !self.local.contains(f) && !self.written.contains(f)
    }

    /// A parameter the program never rebinds: no assignment or update
    /// names it, and no `arguments` object can write it.
    pub(super) fn fixed_param(&self, n: &str) -> bool {
        !self.written.contains(n) && !self.reads.contains_key("arguments")
    }
}

/// The `const`s at the top of one body (not in a block, not in a
/// function nested in it) that a closure literal initializes and whose
/// name binds nothing else there: not a parameter, and declared nowhere
/// else in the body (a block's own `const`, a loop variable, a catch
/// parameter, a nested declaration). Only then does a `return c`
/// anywhere in the body read that const.
pub(super) fn body_consts(
    params: &[Param],
    body: &[Stmt],
    lifted: impl Fn(ExprId) -> Option<String>,
) -> HashMap<String, String> {
    let mut decls: HashMap<&str, usize> = HashMap::new();
    for p in params {
        *decls.entry(p.name.as_str()).or_default() += 1;
    }
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        if let Some(n) = bound_name(s) {
            *decls.entry(n.as_str()).or_default() += 1;
        }
        if !matches!(s, Stmt::FnDecl { .. } | Stmt::ClassDecl { .. }) {
            push_child_stmts(s, &mut stack);
        }
    }
    body.iter()
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                mutable: false,
                init,
                ..
            } if decls.get(name.as_str()) == Some(&1) => Some((name.clone(), lifted(*init)?)),
            _ => None,
        })
        .collect()
}

/// `body` reads `n` nowhere but at the expressions `at`: no other ident,
/// no closure env, no nested declaration that could reach it.
pub(super) fn read_only_at(ast: &Ast, body: &[Stmt], n: &str, at: &[ExprId]) -> bool {
    let mut nested = false;
    crate::ast::walk_stmts(body, &mut |s| {
        nested |= matches!(s, Stmt::FnDecl { .. } | Stmt::ClassDecl { .. });
    });
    if nested {
        return false;
    }
    let mut roots: Vec<ExprId> = Vec::new();
    for s in body {
        visit_stmt_exprs(s, &mut |e| roots.push(e));
    }
    while let Some(e) = roots.pop() {
        match ast.get_expr(e) {
            Expr::Ident(r) if r == n && !at.contains(&e) => return false,
            Expr::Ident(r) if r == "eval" => return false,
            Expr::Closure { captures, .. } if captures.iter().any(|c| c == n) => return false,
            _ => {}
        }
        visit_expr_children(ast, e, &mut |c| roots.push(c));
    }
    true
}

/// The name `s` binds in the scope it sits in.
fn bound_name(s: &Stmt) -> Option<&String> {
    match s {
        Stmt::LetDecl { name, .. } | Stmt::UsingDecl { name, .. } => Some(name),
        Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => Some(var_name),
        Stmt::Try { catch_param, .. } => catch_param.as_ref(),
        Stmt::YieldInto { var, .. } => Some(var),
        Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => Some(name),
        _ => None,
    }
}

/// Every name bound anywhere but by a top-level function declaration:
/// parameters, declarations, loop and catch variables, and functions
/// declared inside a body or a block.
fn local_names(ast: &Ast) -> HashSet<String> {
    let mut top: HashSet<*const Stmt> = HashSet::new();
    let mut heads: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = heads.pop() {
        match s {
            Stmt::Multi(inner) => heads.extend(inner),
            Stmt::ExportDecl { inner: Some(i), .. } => heads.push(i),
            Stmt::FnDecl { .. } => {
                top.insert(s);
            }
            _ => {}
        }
    }
    let mut local = HashSet::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl { params, .. } = s {
            local.extend(params.iter().map(|p| p.name.clone()));
        }
        if let Some(n) = bound_name(s).filter(|_| !top.contains(&(s as *const Stmt))) {
            local.insert(n.clone());
        }
        push_child_stmts(s, &mut stack);
    }
    local
}

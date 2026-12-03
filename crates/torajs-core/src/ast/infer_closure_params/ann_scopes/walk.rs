//! The scopes of a program and the sites each one encloses.

use super::super::super::desugar_with::walk::{expr_children, stmt_exprs};
use super::super::super::infer_closure_lets::lifted_closure_name;
use super::super::super::{Ast, Expr, ExprId, Stmt};
use super::{Await, Scope, Walked};
use std::collections::{HashMap, HashSet};

mod compound;
mod declare;

pub(super) fn walk(ast: &Ast, declared_rets: &HashMap<String, String>) -> Walked {
    let mut b = Builder {
        ast,
        declared_rets,
        scopes: Vec::new(),
        site: HashMap::new(),
        closure_site: HashMap::new(),
        fn_scope: HashMap::new(),
        unannotated: Vec::new(),
        awaits: Vec::new(),
        redeclared: HashSet::new(),
    };
    let root = b.new_scope(None);
    b.hoist_vars(root, &ast.stmts);
    b.declare(root, &ast.stmts);
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, .. } = s {
            let fs = b.function(s, root);
            b.fn_scope.insert(name.as_str(), fs);
        } else {
            b.stmt(s, root);
        }
    }
    // a lifted arrow's captures are the bindings of the scope it
    // was written in
    for (name, at) in &b.closure_site {
        if let Some(&fs) = b.fn_scope.get(name.as_str()) {
            b.scopes[fs as usize].parent = Some(*at);
        }
    }
    b.infer_unannotated();
    let redeclared = &b.redeclared;
    b.awaits
        .retain(|a| !redeclared.contains(&(a.scope, a.name.as_str())));
    Walked {
        scopes: b.scopes,
        site: b.site,
        awaits: b.awaits,
    }
}

struct Builder<'a> {
    ast: &'a Ast,
    declared_rets: &'a HashMap<String, String>,
    scopes: Vec<Scope>,
    site: HashMap<ExprId, u32>,
    closure_site: HashMap<String, u32>,
    fn_scope: HashMap<&'a str, u32>,
    /// The bindings declared without an annotation, each with its scope
    /// and initializer, inferred once every scope has its parent.
    unannotated: Vec<(u32, &'a str, ExprId)>,
    /// The unannotated `let` / `const` bindings an `await` initializes
    awaits: Vec<Await>,
    /// A name declared twice in one scope: which declaration a read
    /// meets depends on where it sits
    redeclared: HashSet<(u32, &'a str)>,
}

impl<'a> Builder<'a> {
    fn new_scope(&mut self, parent: Option<u32>) -> u32 {
        self.scopes.push(Scope {
            parent,
            names: HashMap::new(),
        });
        (self.scopes.len() - 1) as u32
    }

    /// The last annotated declaration of a name in one scope wins, as
    /// in the flat table; an unannotated one only shadows.
    fn bind(&mut self, scope: u32, name: &str, ann: Option<String>) {
        let slot = self.scopes[scope as usize]
            .names
            .entry(name.to_string())
            .or_insert(None);
        if ann.is_some() {
            *slot = ann;
        }
    }

    fn function(&mut self, s: &'a Stmt, parent: u32) -> u32 {
        let Stmt::FnDecl { params, body, .. } = s else {
            unreachable!()
        };
        let fs = self.new_scope(Some(parent));
        for p in params {
            self.bind(fs, &p.name, p.type_ann.clone());
        }
        // a default is evaluated in the parameters' scope (§10.2.11)
        for d in params.iter().filter_map(|p| p.default) {
            self.expr(d, fs);
        }
        self.hoist_vars(fs, body);
        self.declare(fs, body);
        for st in body {
            self.stmt(st, fs);
        }
        fs
    }

    /// A list with a scope of its own, under `parent`.
    fn block(&mut self, list: &'a [Stmt], parent: u32) -> u32 {
        let bs = self.new_scope(Some(parent));
        self.declare(bs, list);
        for s in list {
            self.stmt(s, bs);
        }
        bs
    }

    fn stmt(&mut self, s: &'a Stmt, scope: u32) {
        // a loop head's own expressions read its bindings
        if !matches!(s, Stmt::For { .. }) {
            for e in stmt_exprs(s) {
                self.expr(e, scope);
            }
        }
        match s {
            Stmt::FnDecl { .. } => {
                self.function(s, scope);
            }
            Stmt::Block(list) => {
                self.block(list, scope);
            }
            Stmt::Multi(list) => {
                for m in list {
                    self.stmt(m, scope);
                }
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                self.block(std::slice::from_ref(then_branch), scope);
                if let Some(e) = else_branch {
                    self.block(std::slice::from_ref(e), scope);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                self.block(std::slice::from_ref(body), scope);
            }
            Stmt::For { init, body, .. } => self.for_loop(s, init.as_deref(), body, scope),
            Stmt::ForOf {
                var_name,
                var_type_ann,
                body,
                ..
            } => self.for_of(var_name, var_type_ann.clone(), body, scope),
            Stmt::ForOfSplitIter { var_name, body, .. } => self.for_of(var_name, None, body, scope),
            Stmt::Try {
                body,
                catch_param,
                catch_type,
                catch_body,
                finally_body,
                ..
            } => {
                let catch = (catch_param.as_deref(), catch_type.clone(), &catch_body[..]);
                self.try_stmt(body, catch, finally_body.as_deref(), scope)
            }
            Stmt::Switch { cases, default, .. } => {
                let lists = cases.iter().map(|c| &c.body[..]).chain(default.as_deref());
                self.switch(lists.collect(), scope)
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: ExprId, scope: u32) {
        let node = self.ast.get_expr(e);
        if matches!(node, Expr::Call { .. } | Expr::Assign { .. }) {
            self.site.insert(e, scope);
        }
        if matches!(
            node,
            Expr::Closure { .. } | Expr::Ident(_) | Expr::UndefSlot(_)
        ) && let Some(name) = lifted_closure_name(self.ast, e)
        {
            self.closure_site.entry(name).or_insert(scope);
        }
        for c in expr_children(self.ast, e) {
            self.expr(c, scope);
        }
    }
}

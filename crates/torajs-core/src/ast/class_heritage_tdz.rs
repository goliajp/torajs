//! A class whose definition can never complete (§15.7.14, §9.1.1.1.6).
//!
//! Class definition evaluation reads the heritage before the class's
//! own binding is initialized. When the heritage names a class declared
//! by the same statement list, that binding was created on entry to the
//! list (§14.2.3 block, §16.1.7 script, §14.12 CaseBlock) and is
//! initialized only when its declaration is evaluated. So a class whose
//! parent is declared later in the list, or whose parent's own
//! definition can never complete, throws a ReferenceError where it is
//! written, every time. Every class on an `extends` cycle is such a
//! class.
//!
//! The static class lane lays classes out parent first and walks
//! parent chains assuming they end. This pass runs while the lists are
//! still the ones in the source: each such class becomes
//! `throw ReferenceError` in place, and its declaration, which control
//! cannot reach after the throw, moves to just after its parent's, so
//! the program the class desugar sees declares every parent first. A
//! declaration on a cycle is dropped. A list without such a class is
//! left untouched.

use std::collections::{HashMap, HashSet};

use super::desugar_names::CLASS_EXPR;
use super::{Ast, Expr, ExprId, StaticInit, Stmt};

/// `__new_ReferenceError("Cannot access '<name>' before initialization.")`,
/// the injected native-error factory call.
pub(crate) fn tdz_reference_error(ast: &mut Ast, name: &str) -> ExprId {
    let msg = ast.add_expr(Expr::String(
        format!("Cannot access '{name}' before initialization.").into(),
    ));
    let factory = ast.add_expr(Expr::Ident("__new_ReferenceError".to_string()));
    ast.add_expr(Expr::Call {
        callee: factory,
        args: vec![msg],
    })
}

/// Rewrites every class whose definition can never complete (see the
/// module doc), in every statement list of the program.
pub fn raise_dead_class_heritage(ast: &mut Ast) {
    if ast.next_class_decl_id == 0 {
        return;
    }
    let mut stmts = std::mem::take(&mut ast.stmts);
    list(ast, &mut [&mut stmts]);
    ast.stmts = stmts;
    for i in 0..ast.exprs.len() {
        if let Expr::ArrowFn { body, .. } = &mut ast.exprs[i] {
            let mut body = std::mem::take(body);
            list(ast, &mut [&mut body]);
            if let Expr::ArrowFn { body: b, .. } = &mut ast.exprs[i] {
                *b = body;
            }
        }
    }
}

/// One statement list, given as the segments it is made of in source
/// order (a CaseBlock's clauses; a single segment otherwise).
fn list(ast: &mut Ast, segs: &mut [&mut Vec<Stmt>]) {
    for seg in segs.iter_mut() {
        for s in seg.iter_mut() {
            nested(ast, s);
        }
    }
    raise(ast, segs);
}

/// The statement lists nested in `s`.
fn nested(ast: &mut Ast, s: &mut Stmt) {
    match s {
        Stmt::Block(v) => list(ast, &mut [v]),
        // spliced next to an expression: its statements belong to the
        // surrounding list, and its classes are expression classes
        Stmt::Multi(v) => v.iter_mut().for_each(|c| nested(ast, c)),
        Stmt::Switch {
            cases,
            default,
            default_at,
            ..
        } => {
            let (before, after) = cases.split_at_mut(*default_at);
            let mut segs: Vec<&mut Vec<Stmt>> = before.iter_mut().map(|c| &mut c.body).collect();
            segs.extend(default.as_mut());
            segs.extend(after.iter_mut().map(|c| &mut c.body));
            list(ast, &mut segs);
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            list(ast, &mut [body]);
            list(ast, &mut [catch_body]);
            if let Some(f) = finally_body {
                list(ast, &mut [f]);
            }
        }
        Stmt::FnDecl { body, .. } => list(ast, &mut [body]),
        Stmt::ClassDecl {
            ctor,
            methods,
            static_methods,
            static_init,
            ..
        } => {
            if let Some(c) = ctor {
                list(ast, &mut [&mut c.body]);
            }
            for m in methods.iter_mut().chain(static_methods.iter_mut()) {
                list(ast, &mut [&mut m.body]);
            }
            for i in static_init.iter_mut() {
                if let StaticInit::Block(b) = i {
                    list(ast, &mut [b]);
                }
            }
        }
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            nested(ast, then_branch);
            if let Some(e) = else_branch {
                nested(ast, e);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::Labeled { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::ForOfSplitIter { body, .. } => nested(ast, body),
        Stmt::For { init, body, .. } => {
            if let Some(i) = init {
                nested(ast, i);
            }
            nested(ast, body);
        }
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => nested(ast, inner),
        _ => {}
    }
}

/// A class written directly in the list: its name and the class the
/// heritage names, when that is a bare name. A class expression takes
/// part only when it is the whole expression statement that follows it
/// (`export default class B extends A {}` once the export is
/// unwrapped), which evaluates it right there.
fn class_of<'a>(
    ast: &'a Ast,
    s: &'a Stmt,
    next: Option<&Stmt>,
) -> Option<(&'a str, Option<&'a str>)> {
    let Stmt::ClassDecl { name, parent, .. } = s else {
        return None;
    };
    if name.starts_with(CLASS_EXPR) && !evaluated_next(ast, name, next) {
        return None;
    }
    Some((name.as_str(), ast.parent_ident_name(*parent)))
}

fn evaluated_next(ast: &Ast, name: &str, next: Option<&Stmt>) -> bool {
    matches!(next, Some(Stmt::Expr(e)) if matches!(ast.get_expr(*e), Expr::Ident(n) if n == name))
}

/// What becomes of each class of one list: `dead` for one whose
/// definition can never complete, `cycle` for one on an `extends` cycle.
/// `expr` holds the class expressions taking part.
struct Verdict {
    dead: HashSet<String>,
    cycle: HashSet<String>,
    parent: HashMap<String, String>,
    expr: HashSet<String>,
}

fn judge(ast: &Ast, segs: &[&mut Vec<Stmt>]) -> Option<Verdict> {
    let mut pos: HashMap<&str, usize> = HashMap::new();
    let mut parent: Vec<(&str, &str)> = Vec::new();
    let mut expr: HashSet<String> = HashSet::new();
    for seg in segs.iter() {
        for (i, s) in seg.iter().enumerate() {
            let Some((name, p)) = class_of(ast, s, seg.get(i + 1)) else {
                continue;
            };
            if name.starts_with(CLASS_EXPR) {
                expr.insert(name.to_string());
            }
            let at = pos.len();
            pos.entry(name).or_insert(at);
            if let Some(p) = p {
                parent.push((name, p));
            }
        }
    }
    if pos.len() < 2 || parent.is_empty() {
        return None;
    }
    let in_list: Vec<(&str, &str)> = parent
        .into_iter()
        .filter(|(_, p)| pos.contains_key(p))
        .collect();
    let mut dead: HashSet<&str> = in_list
        .iter()
        .filter(|(c, p)| pos[p] > pos[c])
        .map(|(c, _)| *c)
        .collect();
    if dead.is_empty() {
        return None;
    }
    loop {
        let more: Vec<&str> = in_list
            .iter()
            .filter(|(c, p)| dead.contains(p) && !dead.contains(c))
            .map(|(c, _)| *c)
            .collect();
        if more.is_empty() {
            break;
        }
        dead.extend(more);
    }
    let parent_of: HashMap<&str, &str> = in_list.iter().copied().collect();
    let on_cycle = |c: &str| {
        let mut cur = c;
        for _ in 0..parent_of.len() {
            match parent_of.get(cur) {
                Some(p) if *p == c => return true,
                Some(p) => cur = *p,
                None => return false,
            }
        }
        false
    };
    let cycle = dead.iter().filter(|c| on_cycle(c)).map(|c| c.to_string());
    Some(Verdict {
        cycle: cycle.collect(),
        parent: (in_list.iter())
            .filter(|(c, _)| dead.contains(c))
            .map(|(c, p)| (c.to_string(), p.to_string()))
            .collect(),
        dead: dead.into_iter().map(str::to_string).collect(),
        expr,
    })
}

/// Rewrites the dead classes of one list (see the module doc).
fn raise(ast: &mut Ast, segs: &mut [&mut Vec<Stmt>]) {
    let Some(v) = judge(ast, segs) else {
        return;
    };
    let mut out = Placer {
        segs: vec![Vec::new(); segs.len()],
        emitted: HashSet::new(),
        held: HashMap::new(),
    };
    for (si, seg) in segs.iter_mut().enumerate() {
        for s in std::mem::take(&mut **seg) {
            let name = match &s {
                Stmt::ClassDecl { name, .. }
                    if !name.starts_with(CLASS_EXPR) || v.expr.contains(name) =>
                {
                    name.clone()
                }
                _ => {
                    out.segs[si].push(s);
                    continue;
                }
            };
            if !v.dead.contains(&name) {
                out.declare(si, name, s);
                continue;
            }
            let p = &v.parent[&name];
            let shown = super::class_globals::class_display_name(ast, p).to_string();
            let throw = tdz_reference_error(ast, &shown);
            out.segs[si].push(Stmt::Throw(throw));
            if v.cycle.contains(&name) {
                continue;
            }
            // after the throw when the parent's declaration is gone or
            // already placed; control reaches neither spot
            if v.cycle.contains(p) || out.emitted.contains(p) {
                out.declare(si, name, s);
            } else {
                out.held.entry(p.clone()).or_default().push((name, s));
            }
        }
    }
    assert!(
        out.held.is_empty(),
        "internal: a moved class declaration lost its parent's place"
    );
    for (seg, placed) in segs.iter_mut().zip(out.segs) {
        **seg = placed;
    }
}

/// The rebuilt segments of one list, with the declarations waiting for
/// their parent's to be placed.
struct Placer {
    segs: Vec<Vec<Stmt>>,
    emitted: HashSet<String>,
    held: HashMap<String, Vec<(String, Stmt)>>,
}

impl Placer {
    /// Places the declaration of `name` in segment `si`, followed by
    /// the held declarations of the classes extending it.
    fn declare(&mut self, si: usize, name: String, s: Stmt) {
        self.segs[si].push(s);
        let children = self.held.remove(&name).unwrap_or_default();
        self.emitted.insert(name);
        for (c, cs) in children {
            self.declare(si, c, cs);
        }
    }
}

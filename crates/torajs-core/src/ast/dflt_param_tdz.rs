//! Default-parameter TDZ (rotation 275 刀 3) — §8.6.2
//! IteratorBindingInitialization order: a parameter's default
//! initializer runs in the params environment where the parameter
//! itself and every LATER parameter are still uninitialized, so a
//! bare read of either must throw a ReferenceError at call time
//! (`function f(x = x)` / `f(a = b, b)` — the test262
//! `dflt-params-ref-self` / `-ref-later` families).
//!
//! tr evaluates defaults at the CALL SITE (`apply_default_args`
//! padding), where such a name resolves to the outer scope (or
//! nothing) instead of the params environment — `x = x` silently
//! read the outer `x`. This pass rewrites the default expression IN
//! PLACE (arena slot overwrite, the `ast_desugar_promise_try`
//! pattern) to an immediately-invoked zero-param arrow that throws:
//!
//! ```text
//! x = x   ⇒   x = (() => { throw new ReferenceError("...") })()
//! ```
//!
//! Every consumer of the default ExprId (call-site padding, spread
//! expansion) picks the rewrite up for free, and a call that DOES
//! supply the argument never evaluates it — exactly the spec's
//! lazy-initializer semantics.
//!
//! Scope of the rewrite: every reference to the parameter itself or a
//! later one that the default evaluates outside a nested function —
//! those bindings stay uninitialized for the whole initializer, so
//! reaching the reference is what raises, wherever it sits (`x = x +
//! 1`, `a = (b &&= 0), b`). A read becomes the throwing call in place;
//! a write keeps its value ahead of the throw (§13.15.2 evaluates the
//! value before PutValue raises, §9.1.1.1.5 step 3). A closure capture
//! (`a = () => b, b`) stays untouched: it may run after the binding
//! initializes. Runs after `desugar_classes` (methods are flat `__cm_`
//! FnDecls; hidden leading params never collide with user names) and
//! before `lift_arrow_fns` (the minted arrow needs its env like any
//! other).

use super::desugar_with::walk::{expr_children, stmt_children_ref, stmt_exprs};
use super::{Ast, Expr, ExprId, Param, Stmt};
use crate::ast::type_ann::kw;
use std::collections::HashSet;

pub(crate) fn run(ast: &mut Ast) {
    let mut hits: Vec<Hit> = Vec::new();
    // Async functions take the rewrite too. §15.8.4 step 3 wants a
    // param-initializer throw as a REJECTION of the returned promise,
    // and that is what it becomes: the minted IIFE is a closed function
    // literal, so `materialize_expr_defaults` moves it off the call-site
    // pad into a body guard — inside the async `try` for a
    // synchronously lowered body, inside the driver's `try` for a moved
    // one — and the throw is caught there. Left on the pad (the
    // rotation-275 skip) the bare `x` resolved to the CALLER's `x` and
    // the body ran: the 18 `dflt-params-ref-{self,later}` async cases
    // (642-07). Async generators were never skipped — their §15.6.2
    // param throw is synchronous, which the pad gives for free.
    for s in &ast.stmts {
        if let Stmt::FnDecl { params, .. } = s {
            collect_param_hits(ast, params, &mut hits);
        }
    }
    for e in &ast.exprs {
        if let Expr::ArrowFn { params, .. } = e {
            collect_param_hits(ast, params, &mut hits);
        }
    }
    for hit in hits {
        match hit {
            Hit::Read(eid, name) => rewrite_to_throw_iife(ast, eid, &name),
            Hit::Write(eid, value, name) => {
                let call = tdz_throw_iife(ast, &name, None, kw::ANY);
                let right = ast.add_expr(call);
                ast.exprs[eid.0 as usize] = Expr::Sequence { left: value, right };
            }
        }
    }
}

/// A reference a default reaches while the binding is uninitialized:
/// a read (the node raises in place), or a write with its value.
enum Hit {
    Read(ExprId, String),
    Write(ExprId, ExprId, String),
}

/// Every reference in a default to its own parameter or a later
/// sibling that the default itself evaluates.
fn collect_param_hits(ast: &Ast, params: &[Param], hits: &mut Vec<Hit>) {
    for (i, p) in params.iter().enumerate() {
        let Some(d) = p.default else {
            continue;
        };
        let names: HashSet<&str> = params[i..].iter().map(|q| q.name.as_str()).collect();
        let named = |t: ExprId| match ast.get_expr(t) {
            Expr::Ident(n) if names.contains(n.as_str()) => Some(n.clone()),
            _ => None,
        };
        let mut seen = HashSet::new();
        let mut stack = vec![d];
        while let Some(e) = stack.pop() {
            if !seen.insert(e) {
                continue;
            }
            match ast.get_expr(e) {
                Expr::Ident(n) if names.contains(n.as_str()) => hits.push(Hit::Read(e, n.clone())),
                // `new b()` and `b++` read `b` before anything else
                Expr::New { class_name, .. } if names.contains(class_name.as_str()) => {
                    hits.push(Hit::Read(e, class_name.clone()));
                }
                Expr::PostIncr { target, .. } if let Some(n) = named(*target) => {
                    hits.push(Hit::Read(e, n));
                }
                Expr::Assign { target, value } if let Some(n) = named(*target) => {
                    hits.push(Hit::Write(e, *value, n));
                    stack.push(*value);
                }
                // a closure may run once the binding exists, and
                // deleting a binding never reads it
                Expr::ArrowFn { .. } => {}
                Expr::Delete { expr } if named(*expr).is_some() => {}
                Expr::Call { callee, .. } if let Some(roots) = iife_roots(ast, *callee, &names) => {
                    stack.extend(expr_children(ast, e));
                    stack.extend(roots);
                }
                _ => stack.extend(expr_children(ast, e)),
            }
        }
    }
}

/// An arrow called where it is written runs inside the default, so its
/// own defaults and body read the parameters while they are still
/// uninitialized (`a = ((x = b) => x)(), b`). Only a plain arrow that
/// binds none of `names` itself: an async body's throw rejects instead.
fn iife_roots(ast: &Ast, callee: ExprId, names: &HashSet<&str>) -> Option<Vec<ExprId>> {
    let Expr::ArrowFn { params, body, .. } = ast.get_expr(callee) else {
        return None;
    };
    if ast.fn_expr_exprs.contains(&callee) || ast.async_fn_value_exprs.contains(&callee) {
        return None;
    }
    let mut bound: HashSet<&str> = params.iter().map(|p| p.name.as_str()).collect();
    for s in body {
        super::tdz_reads::collect_bound_names(s, &mut bound);
    }
    if bound.iter().any(|n| names.contains(n)) {
        return None;
    }
    let mut roots: Vec<ExprId> = params.iter().filter_map(|p| p.default).collect();
    let mut todo: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = todo.pop() {
        roots.extend(stmt_exprs(s));
        todo.extend(stmt_children_ref(s));
    }
    Some(roots)
}

/// Overwrite the default's arena slot with
/// `(() : any => { throw __new_ReferenceError("...") })()`.
///
/// The factory call goes straight at the `desugar_classes`-synthesized
/// `__new_ReferenceError` (the injected native-error class) — this
/// pass runs after the `Expr::New`-rewriting passes, so a fresh `New`
/// node would reach the checker unresolved.
fn rewrite_to_throw_iife(ast: &mut Ast, eid: ExprId, name: &str) {
    let call = tdz_throw_iife(ast, name, None, kw::ANY);
    ast.exprs[eid.0 as usize] = call;
}

/// The node itself: `((): <return_type> => { [<before>;] throw
/// __new_ReferenceError("Cannot access '<name>' before initialization")
/// })()`, returned rather than stored so the caller decides which slot
/// it overwrites. `before` is an expression to evaluate ahead of the
/// throw — the right-hand side of a dead-zone WRITE (§13.15.2 evaluates
/// the value before PutValue raises). Shared with the machine-body
/// dead zone (`desugar_generators_tdz`, RFC 20260915 item 2).
/// `return_type` is `any` where the call stands for the binding's value,
/// `never` where the caller keeps it off the value's type.
pub(super) fn tdz_throw_iife(
    ast: &mut Ast,
    name: &str,
    before: Option<ExprId>,
    return_type: &str,
) -> Expr {
    let msg = ast.add_expr(Expr::String(
        format!("Cannot access '{name}' before initialization.").into(),
    ));
    let factory = ast.add_expr(Expr::Ident("__new_ReferenceError".to_string()));
    let err = ast.add_expr(Expr::Call {
        callee: factory,
        args: vec![msg],
    });
    let mut body = Vec::new();
    if let Some(b) = before {
        body.push(Stmt::Expr(b));
    }
    body.push(Stmt::Throw(err));
    let arrow = ast.add_expr(Expr::ArrowFn {
        params: vec![],
        return_type: Some(return_type.to_string()),
        body,
    });
    Expr::Call {
        callee: arrow,
        args: vec![],
    }
}

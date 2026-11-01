//! What each site of a binding initialized at its import becomes:
//! `(counter >= k || <raise>, <site>)`, `k` the binding's place among
//! its evaluation function's writes. The raise is a call to one
//! top-level function the pass declares for the whole program, typed
//! `boolean` so the guard is a compare and a branch, and nothing of it
//! is left to hold once it passes.

use crate::ast::desugar_generators_tdz_flag::{Site, dead_copy};
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};

/// `function <raise>(m: string): boolean { throw __new_ReferenceError(m) }`
pub(super) fn raise_decl(ast: &mut Ast, raise: &str) -> Stmt {
    let factory = ast.add_expr(Expr::Ident("__new_ReferenceError".to_string()));
    let msg = ast.add_expr(Expr::Ident("m".to_string()));
    let err = ast.add_expr(Expr::Call {
        callee: factory,
        args: vec![msg],
    });
    Stmt::FnDecl {
        name: raise.to_string(),
        type_params: Vec::new(),
        params: vec![Param {
            name: "m".into(),
            type_ann: Some("string".into()),
            default: None,
            is_rest: false,
        }],
        return_type: Some("boolean".into()),
        body: vec![Stmt::Throw(err)],
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}

fn raise_call(ast: &mut Ast, raise: &str, name: &str) -> ExprId {
    let callee = ast.add_expr(Expr::Ident(raise.to_string()));
    let msg = ast.add_expr(Expr::String(
        format!("Cannot access '{name}' before initialization.").into(),
    ));
    ast.add_expr(Expr::Call {
        callee,
        args: vec![msg],
    })
}

/// The binding's place among its evaluation function's writes, and
/// the counter of how many of them have run.
pub(super) struct Gate<'a> {
    pub(super) counter: &'a str,
    pub(super) ordinal: u32,
    pub(super) raise: &'a str,
}

/// `counter >= ordinal || <raise>`, the dead arm preceded by `before`
fn check(ast: &mut Ast, gate: &Gate<'_>, name: &str, before: Option<ExprId>) -> ExprId {
    let counter = ast.add_expr(Expr::Ident(gate.counter.to_string()));
    let ordinal = ast.add_expr(Expr::Number(f64::from(gate.ordinal)));
    let left = ast.add_expr(Expr::BinOp {
        op: BinOp::Ge,
        left: counter,
        right: ordinal,
    });
    let raise = gate.raise;
    let mut right = raise_call(ast, raise, name);
    if let Some(b) = before {
        right = ast.add_expr(Expr::Sequence { left: b, right });
    }
    ast.add_expr(Expr::BinOp {
        op: BinOp::LOr,
        left,
        right,
    })
}

/// The site, in place, becomes `(<check>, <site>)`: the site itself
/// runs only once the binding is initialized, so its value is the one
/// it always had. `done` holds the binding's writes already rewritten,
/// `(node, site)`: a later write's copy keeps only their checks.
pub(super) fn rewrite(
    ast: &mut Ast,
    site: Site,
    name: &str,
    gate: &Gate<'_>,
    done: &mut Vec<(ExprId, ExprId)>,
) {
    let (node, before) = match site {
        Site::Read(eid) => (eid, None),
        // the right-hand side is evaluated before the PutValue that
        // throws (§13.15.2 step 1.f): the dead arm evaluates its own
        // copy, taken once the sites inside it are rewritten
        Site::Write { assign, value } => (assign, Some(dead_copy(ast, value, done))),
        Site::Incr { node, .. } => (node, None),
    };
    let left = check(ast, gate, name, before);
    let site = ast.exprs[node.0 as usize].clone();
    let right = ast.add_expr(site);
    ast.exprs[node.0 as usize] = Expr::Sequence { left, right };
    if before.is_some() {
        done.push((node, right));
    }
}

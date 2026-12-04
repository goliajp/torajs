//! What each site of a binding initialized at its import becomes:
//! `(counter >= k || <raise>, <site>)`, `k` the binding's place among
//! its evaluation function's writes. The raise is a call to one
//! top-level function the pass declares for the whole program, typed
//! `boolean` so the guard is a compare and a branch, and nothing of it
//! is left to hold once it passes. A write keeps its right-hand side in
//! place and files its check in `Ast::guarded_writes`.

use crate::ast::desugar_generators_tdz_flag::Site;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};

/// `function <raise>(m: string): boolean { __torajs_tdz_raise(m); throw
/// false }`, `m` the binding's name: the runtime raiser records the
/// pending ReferenceError and the call's throw check carries it out, so
/// the `throw` is never reached.
pub(super) fn raise_decl(ast: &mut Ast, raise: &str) -> Stmt {
    let m = ast.add_expr(Expr::Ident("m".to_string()));
    let call = crate::ast::dflt_param_tdz::tdz_raise_call(ast, m);
    let unreached = ast.add_expr(Expr::Bool(false));
    Stmt::FnDecl {
        name: raise.to_string(),
        type_params: Vec::new(),
        params: vec![param("m", kw::STRING)],
        return_type: Some(kw::boolean()),
        body: vec![Stmt::Expr(call), Stmt::Throw(unreached)],
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}

fn param(name: &str, ty: &str) -> Param {
    Param {
        name: name.into(),
        type_ann: Some(ty.into()),
        default: None,
        is_rest: false,
    }
}

fn raise_call(ast: &mut Ast, raise: &str, name: &str) -> ExprId {
    let callee = ast.add_expr(Expr::Ident(raise.to_string()));
    let name = ast.add_expr(Expr::String(name.into()));
    ast.add_expr(Expr::Call {
        callee,
        args: vec![name],
    })
}

/// The binding's place among its evaluation function's writes, the
/// counter of how many of them have run, and the function the guard
/// raises through.
pub(super) struct Gate<'a> {
    pub(super) counter: &'a str,
    pub(super) ordinal: u32,
    pub(super) raise: &'a str,
}

/// `counter >= ordinal || <raise>`
fn check(ast: &mut Ast, gate: &Gate<'_>, name: &str) -> ExprId {
    let counter = ast.add_expr(Expr::Ident(gate.counter.to_string()));
    let ordinal = ast.add_expr(Expr::Number(f64::from(gate.ordinal)));
    let left = ast.add_expr(Expr::BinOp {
        op: BinOp::Ge,
        left: counter,
        right: ordinal,
    });
    let right = raise_call(ast, gate.raise, name);
    ast.add_expr(Expr::BinOp {
        op: BinOp::LOr,
        left,
        right,
    })
}

/// A read or an update, in place, becomes `(<check>, <site>)`: the
/// site itself runs only once the binding is initialized, so its value
/// is the one it always had. A write `x = v` stays as it is, its check
/// filed beside it: the right-hand side runs before the PutValue that
/// throws (§13.15.2 step 1.e), keeps the place the assignment's
/// contextual typing reads, and is not copied, so a write nested in it
/// costs one more check, not a second right-hand side.
pub(super) fn rewrite(ast: &mut Ast, site: Site, name: &str, gate: &Gate<'_>) {
    let node = match site {
        Site::Write { assign, .. } => {
            let ok = check(ast, gate, name);
            ast.guarded_writes.insert(assign, ok);
            return;
        }
        Site::Read(eid) => eid,
        Site::Incr { node, .. } => node,
    };
    let left = check(ast, gate, name);
    let site = ast.exprs[node.0 as usize].clone();
    let right = ast.add_expr(site);
    ast.exprs[node.0 as usize] = Expr::Sequence { left, right };
}

/// A read of a `number` / `boolean` typed `var` becomes
/// `counter >= ordinal ? x : <undefined>`: until its import writes it
/// the binding is undefined, which its slot has no bit pattern for.
/// Writes and updates are left alone — a `var` has no dead zone.
pub(super) fn read_undefined(
    ast: &mut Ast,
    site: Site,
    name: &str,
    gate: &Gate<'_>,
    undefined: &Expr,
) {
    let Site::Read(eid) = site else {
        return;
    };
    let counter = ast.add_expr(Expr::Ident(gate.counter.to_string()));
    let ordinal = ast.add_expr(Expr::Number(f64::from(gate.ordinal)));
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::Ge,
        left: counter,
        right: ordinal,
    });
    let then_branch = ast.add_expr(Expr::Ident(name.to_string()));
    let else_branch = ast.add_expr(undefined.clone());
    ast.exprs[eid.0 as usize] = Expr::Ternary {
        cond,
        then_branch,
        else_branch,
    };
}

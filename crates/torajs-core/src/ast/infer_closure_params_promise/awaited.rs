//! The type an `await` of a call gives, when the declarations prove the
//! value the promise settles (§27.7.5.3). Only a proof counts: an
//! awaited binding hands its methods' arrows no `any` twin, so a value
//! that may be of another kind must leave it untyped. A function
//! declared `Promise<C>` that resolves a value of any kind settles that
//! value as it is, and the checker gives such a call `Promise<any>`.

use super::PromiseTables;
use super::handler_lane::typed_lane_handler;
use super::receiver::{declared_return, returns};
use crate::ast::infer_closure_params::{Anns, class_type, fn_class_ret, infer_lit_ann};
use crate::ast::type_ann::kw;
use crate::ast::written_call::written_member_call;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ast_desugar_builtin_new::promise::context::promise_inner;
use crate::check::Type;
use crate::check::awaited::may_be_thenable;
use crate::check_type_of_call_promise_then::is_reject_mint;

/// The type the await `read` (an `e.value` the parser marked) gives:
/// a primitive, an instance of a class with no `then`, or an array of
/// either. Any other object reaches the binding with the widths of
/// whatever built it.
pub(in crate::ast) fn awaited_ann(
    ast: &Ast,
    read: ExprId,
    t: &PromiseTables<'_>,
) -> Option<String> {
    if !ast.await_value_reads.contains(&read) {
        return None;
    }
    let Expr::Member { obj, .. } = ast.get_expr(read) else {
        return None;
    };
    let inner = proven_inner(ast, *obj, t)?;
    let elem = inner.strip_suffix("[]").unwrap_or(&inner);
    (primitive(elem) || plain_class(ast, elem)).then_some(inner)
}

/// What the promise `e` evaluates to settles, as far as the
/// declarations prove it: a call of a function or a class's own method
/// that proves it, `Promise.resolve` of a value whose type is certain,
/// or a `.then` whose handler declares what it returns. Any other shape
/// proves nothing, a name included: what a binding holds is only as
/// certain as its initializer, which the checker may retype.
fn proven_inner(ast: &Ast, e: ExprId, t: &PromiseTables<'_>) -> Option<String> {
    let Expr::Call { callee, .. } = ast.get_expr(e) else {
        return None;
    };
    // a class's method is written `__cm_C__m(x)` by now: read it as the
    // method call it was, never by its name
    let Some(w) = written_member_call(ast, e) else {
        let Expr::Ident(f) = ast.get_expr(*callee) else {
            return None;
        };
        return proven_call(ast, f, t);
    };
    if w.face.is_some() {
        return None;
    }
    if let Some(f) = t.own_method_of(ast, e, w.recv, w.method) {
        return proven_call(ast, &f, t);
    }
    let promise = matches!(ast.get_expr(w.recv), Expr::Ident(p) if p == "Promise")
        && !t.bindings.declared("Promise");
    match (w.method, w.args) {
        ("resolve", &[arg]) if promise => certain_value(ast, arg, t.scopes.at(ast, e)),
        ("then", &[handler]) => declared_then(ast, (e, w.recv, handler), t),
        _ => None,
    }
}

/// The type of `arg` when no retyping can change it: a class instance
/// `new K(..)` builds (no constructor of `K` returns another object), a
/// primitive literal, or an awaited binding already proved. A declared
/// return or field says less: the checker turns one that may hold a
/// value of any kind into `any`.
fn certain_value(ast: &Ast, arg: ExprId, anns: Anns<'_>) -> Option<String> {
    let class = match ast.get_expr(arg) {
        Expr::New { class_name, .. } => class_name.clone(),
        Expr::Call { callee, .. } => {
            let Expr::Ident(f) = ast.get_expr(*callee) else {
                return None;
            };
            let k = f.strip_prefix("__new_")?;
            if fn_class_ret(ast, f, anns.contains_key(f)).as_deref() != Some(k) {
                return None;
            }
            k.to_string()
        }
        Expr::Ident(n) => return anns.awaited(n).cloned(),
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) => return infer_lit_ann(ast, arg),
        _ => return None,
    };
    (class_type(ast, &class).is_some() && !ast.ctor_return_override.contains(&class))
        .then_some(class)
}

/// `src.then(handler)` where `handler` declares its return `R`: the
/// derived promise settles an `R` (the value of a returned `Promise<R>`
/// adopted). `src` must be a promise: one proved, or one a compiler
/// intrinsic answers. A handler whose parameter is typed and a source
/// of `any` would run the handler's any twin, which settles a value of
/// any kind, so such a source proves nothing.
fn declared_then(
    ast: &Ast,
    (call, src, handler): (ExprId, ExprId, ExprId),
    t: &PromiseTables<'_>,
) -> Option<String> {
    let name = match ast.get_expr(handler) {
        Expr::Closure { fn_name, .. } => fn_name.as_str(),
        Expr::Ident(n) if n.starts_with("__closure_") => n.as_str(),
        Expr::Ident(n) if !t.scopes.at(ast, call).contains_key(n) => n.as_str(),
        _ => return None,
    };
    let ret = (ast.stmts.iter()).find_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            type_params,
            return_type: Some(r),
            ..
        } if n == name && type_params.is_empty() => Some(r),
        _ => None,
    })?;
    let source_ok = match t.deeper(|| proven_inner(ast, src, t)) {
        Some(s) => !kw::is_any(&s) || !typed_lane_handler(ast, name),
        None => intrinsic_call(ast, src, t),
    };
    source_ok.then(|| promise_inner(ret).unwrap_or_else(|| ret.clone()))
}

/// A call of a compiler intrinsic the program does not declare, such as
/// the kernel behind the injected `fetch`, whose type the checker owns.
fn intrinsic_call(ast: &Ast, e: ExprId, t: &PromiseTables<'_>) -> bool {
    matches!(ast.get_expr(e), Expr::Call { callee, .. }
        if matches!(ast.get_expr(*callee), Expr::Ident(f)
            if f.starts_with("__torajs_") && !t.bindings.declared(f)))
}

/// A call of the program's one function `f` declared `Promise<T>`: an
/// async one settles a `T` when the sniff proved its returns are, any
/// other when each of its returns, past the rejections, settles a `T`.
fn proven_call(ast: &Ast, f: &str, t: &PromiseTables<'_>) -> Option<String> {
    let d = t.bindings.sole(f)?;
    if d.ann.is_some() || d.init.is_some() {
        return None;
    }
    let (ret, body) = declared_return(ast, f)?;
    let inner = promise_inner(ret)?;
    if ast.async_fns.contains(f) {
        return ast.async_proved_returns.contains_key(f).then_some(inner);
    }
    let rets: Vec<ExprId> = (returns(body).into_iter())
        .filter(|e| !is_reject_mint(ast, *e))
        .collect();
    let proved = !rets.is_empty()
        && rets
            .iter()
            .all(|r| t.deeper(|| proven_inner(ast, *r, t)).as_deref() == Some(inner.as_str()));
    proved.then_some(inner)
}

fn primitive(t: &str) -> bool {
    matches!(t, "string" | "number" | "boolean" | "bigint")
}

/// A non-generic class of the program on which no `then` is declared,
/// up or down its line, so awaiting an instance gives the instance.
fn plain_class(ast: &Ast, name: &str) -> bool {
    let has_fn =
        |n: &str| (ast.stmts.iter()).any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == n));
    class_type(ast, name).is_some()
        && !name.contains('<')
        && ast
            .class_type_params
            .get(name)
            .is_none_or(|tps| tps.is_empty())
        && !may_be_thenable(&Type::ClassRef(name.to_string()), ast, &has_fn)
}

//! The answers the compiler actually gives, printed beside the shadow
//! ones: the lowered repr of every function-typed parameter, return,
//! global and let, the function values converted into cells on the way
//! (K1 a declared function into its shell's cell, K2 a choice among
//! declared functions, K3 a bare address looked up at run time), and
//! the cells that reach a bare-address slot.

use super::{emit, on};
use crate::ast::{Ast, ExprId, Stmt};
use crate::ssa::{FnTable, Module, Operand, Type};
use crate::ssa_lower::LowerCtx;
use std::collections::{HashMap, HashSet};

fn repr(ty: Type) -> Option<&'static str> {
    match ty {
        Type::FnSig(_) => Some("F"),
        Type::Closure(_) => Some("C"),
        _ => None,
    }
}

fn at(ast: &Ast, e: Option<ExprId>) -> String {
    let span = e.and_then(|e| ast.expr_spans.get(e.0 as usize));
    span.map_or("-".to_string(), |s| s.start.to_string())
}

/// Every declared function's function-typed parameters and return, and
/// every function-typed global, as lowering registered them.
pub(crate) fn sigs(
    ast: &Ast,
    module: &Module,
    fn_table: &FnTable,
    globals: &HashMap<String, Type>,
) {
    if !on() {
        return;
    }
    super::why::step(ast, "lower");
    for s in crate::ast::toplevel_stmts_flat(ast) {
        let Stmt::FnDecl { name, params, .. } = s else {
            continue;
        };
        for (i, p) in params.iter().enumerate() {
            let r = super::ann_repr(p.type_ann.as_deref());
            if let Some(r) = r {
                let r = if r { "C" } else { "F" };
                emit(&["today", "param", name, &i.to_string(), "-", r]);
            }
        }
        let ret = fn_table.get(name).map(|f| module.funcs[f.0 as usize].ret);
        if let Some(r) = ret.and_then(repr) {
            emit(&["today", "ret", name, "-", "-", r]);
            if r == "C" {
                super::why::lowered("ret-ty", "ret", name, "-", "-");
            }
        }
    }
    for (name, ty) in globals {
        if let Some(r) = repr(*ty) {
            emit(&["today", "global", "-", name, "-", r]);
            if r == "C" {
                super::why::lowered("global-slot", "let", "-", name, "-");
            }
        }
    }
}

/// A let slot of a function type declared `ty` and initialized with
/// `val`, in the repr the declaration then gives it: a cell keeps the
/// slot a cell whatever the annotation said.
pub(crate) fn let_slot(ctx: &LowerCtx, name: &str, init: ExprId, ty: Type, val: &Operand) {
    if !on() {
        return;
    }
    let val_ty = ctx.operand_ty(val);
    bad_edge(ctx, "let", Some(init), ty, val_ty);
    let (at, step) = (init.0.to_string(), ["let-ty", "let-override"]);
    let step = match (ty, val_ty) {
        (Type::FnSig(_), Type::Closure(_)) => step[1],
        (Type::Closure(_), _) => step[0],
        _ => "",
    };
    let ty = match (ty, val_ty) {
        (Type::FnSig(sig), Type::Closure(_)) => Type::Closure(sig),
        _ => ty,
    };
    if let Some(r) = repr(ty) {
        emit(&["today", "let", &ctx.f.name, name, &at, r]);
    }
    if !step.is_empty() {
        super::why::lowered(step, "let", &ctx.f.name, name, &at);
    }
}

/// A let a specialized lane lowered, in the repr of the local it bound
/// (a lane that promotes the binding to a global binds none here).
pub(crate) fn bound_let(ctx: &LowerCtx, name: &str, init: ExprId) {
    if on()
        && let Some(r) = ctx.locals.get(name).and_then(|l| repr(l.ty))
    {
        let at = init.0.to_string();
        emit(&["today", "let", &ctx.f.name, name, &at, r]);
        if r == "C" {
            super::why::lowered("let-lane", "let", &ctx.f.name, name, &at);
        }
    }
}

/// A function value converted into a cell (`kind` K1 / K2 / K3).
pub(crate) fn conv(ctx: &LowerCtx, kind: &str, origin: Option<ExprId>) {
    if on() {
        emit(&["conv", kind, &ctx.f.name, &at(ctx.ast, origin)]);
    }
}

/// A closure cell meeting a bare-address slot (`kind` arg / let / ret).
pub(crate) fn bad_edge(ctx: &LowerCtx, kind: &str, origin: Option<ExprId>, slot: Type, val: Type) {
    if on() && matches!(slot, Type::FnSig(_)) && matches!(val, Type::Closure(_)) {
        let leaves = origin.map_or_else(Vec::new, |e| {
            crate::ast_closure_param_tag_member::passthrough_leaves(ctx.ast, e)
        });
        let ids: Vec<String> = leaves.iter().map(|e| e.0.to_string()).collect();
        let ids = if ids.is_empty() {
            "-".to_string()
        } else {
            ids.join(",")
        };
        emit(&["bad", kind, &ctx.f.name, &at(ctx.ast, origin), &ids]);
    }
}

/// Each named function the collector rewrote into its shell's cell, with
/// the axis that chose it (`let-init` for the let-initializer pass, which
/// keeps no axis of its own).
pub(crate) fn cwrap(rewrites: &[(ExprId, String)], axes: &[(ExprId, &'static str)]) {
    if !on() {
        return;
    }
    let axes: HashMap<ExprId, &str> = axes.iter().copied().collect();
    for (e, target) in rewrites {
        let axis = axes.get(e).copied().unwrap_or("let-init");
        emit(&["cwrap", axis, &e.0.to_string(), target]);
    }
}

/// The returns and parameters the post-check retag moved to cells.
pub(crate) fn any_ret(lane: &HashSet<String>, params: &HashSet<(String, usize)>) {
    if !on() {
        return;
    }
    for f in lane {
        emit(&["anyret", "ret", f]);
    }
    for (f, i) in params {
        emit(&["anyret", "param", f, &i.to_string()]);
    }
}

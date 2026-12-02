//! Does a `let` initializer hand back the cell repr of a callable? The
//! answer [`super::initial_let_ty`] re-reprs a FnSig-annotated slot by.

use crate::ast::{Expr, ExprId, type_ann::marker};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

/// Rotations 358/359 — does this init expression hand back the CELL
/// repr of a callable? A FnSig-annotated slot fed a cell would
/// `call_indirect` the cell header (EXIT=138, the as-any hole's
/// family), so `initial_let_ty` re-reprs the slot to Closure when
/// this answers true. Keyed on SSA repr, never on the checked
/// Function type: a FnSig-repr source (forwarder-wrapped read bound
/// earlier) is a real code address and must keep direct dispatch.
///
/// - closure literal — every arrow lifts to `Expr::Closure` and
///   mints an env cell (chunk 734).
/// - ident — the source binding's recorded repr is Closure (r358), a
///   local's or a module global's, or `any`: a box only ever carries
///   the cell of a callable (`const h = fs[0]` of an array whose
///   element admits `undefined`), behind `!` too.
/// - struct fn-field member read — the field slot is Closure-typed
///   by construction (`tag_struct_field_closure_types` retags every
///   struct-field fn annotation `__cls(`), so the read hands back a
///   cell (r358).
/// - call — the callee's ret repr is Closure (`effective_ret_ty`
///   upgrades a fn-sig-annotated ret whose body returns closures;
///   the value arriving here IS that cell) (r359).
/// - index — an element read of an array the checker typed with a
///   function element: the array's slots are Closure-repr.
/// - ternary / nullish — both arms yield cells, or one does and the
///   other is a null literal (r359; a mixed cell/code-address pair
///   keeps the FnSig repr and the pre-existing behavior — re-repring
///   the slot would just move which arm jumps wrong), except a method
///   value beside a top-level function, whose join boxes both arms,
///   or a cell beside a top-level function, which the join turns into
///   its cell. `??`, `||` and `&&` join in the left's slot.
/// - `null` / `undefined` literal — nothing to dispatch directly, so a
///   code-address slot buys nothing; the closure slot spells
///   `undefined` with the same generic cell a FnSig slot does, and it
///   also holds a closure the binding is later given.
/// - builtin static read as a value (`Array.isArray`, `Math.max`,
///   `parseInt`) — the interned ns-static cell; the same judgment routes
///   the binding's calls through its boxed entry (`record_binding_flags`).
///   A module binding spelled like the builtin is the user's value.
pub(super) fn init_yields_closure_cell(ctx: &LowerCtx, init: ExprId) -> bool {
    let builtin_static =
        crate::ssa_lower_stmt_let_decl_method_value::ns_static_member_init_id(ctx, init).is_some()
            && !matches!(ctx.ast.get_expr(init), Expr::Ident(n)
                if ctx.locals.contains_key(n) || ctx.globals.contains_key(n));
    builtin_static || shape_yields_cell(ctx, init)
}

/// [`init_yields_closure_cell`] by the init's expression shape.
fn shape_yields_cell(ctx: &LowerCtx, init: ExprId) -> bool {
    match ctx.ast.get_expr(init) {
        Expr::Closure { .. } => true,
        // the assertion has no runtime face (`const g: F = h!`)
        Expr::As { expr, ty_ann } if marker::is_nonnull(ty_ann) => {
            init_yields_closure_cell(ctx, *expr)
        }
        Expr::Null => true,
        Expr::Ident(n) if n == "undefined" && !ctx.locals.contains_key(n) => true,
        Expr::Ident(n) => match ctx.locals.get(n) {
            Some(li) => matches!(li.ty, Type::Closure(_) | Type::Any),
            // a module global a body reads (`const h: H | undefined = g`)
            None => matches!(ctx.globals.get(n), Some(Type::Closure(_) | Type::Any)),
        },
        Expr::Member { obj, name } => member_yields_cell(ctx, init, *obj, name),
        // an element of a function array, whatever the array expression
        // (`hs[0]`, `this.fs[0]`, `mk()[0]`, `hs.at(-1)!`): its slots are
        // Closure-repr (`ssa_lower_parse_type::parse_arr_suffix`), or
        // boxed when the element type admits `undefined`, a box that
        // carries the cell
        Expr::Index { .. } | Expr::As { .. } | Expr::Call { .. }
            if crate::check::face_slots::elem_source(ctx.ast, init).is_some_and(|obj| {
                matches!(ctx.expr_types.get(&obj),
                    Some(crate::check::Type::Array(elem))
                        if crate::check::face_slots::is_fn_elem(elem))
            }) =>
        {
            true
        }
        Expr::Call { .. } => matches!(call_ret_ty(ctx, init), Some(Type::Closure(_))),
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            cell_arms(ctx, [*then_branch, *else_branch])
                || fn_beside_cell(ctx, [*then_branch, *else_branch])
        }
        Expr::Nullish { lhs, rhs } => {
            cell_arms(ctx, [*lhs, *rhs]) || left_cell_joins(ctx, *lhs, *rhs)
        }
        Expr::BinOp {
            op: crate::ast::BinOp::LOr,
            left,
            right,
        } => left_cell_joins(ctx, *left, *right),
        // a null literal on the left of `&&` is the value itself
        Expr::BinOp {
            op: crate::ast::BinOp::LAnd,
            left,
            right,
        } => nullish(ctx, *left) || left_cell_joins(ctx, *left, *right),
        _ => false,
    }
}

/// The repr a call hands back: a named function's declared return, a
/// local callable's return, or the return of the callable an inner
/// call hands back (`mk()()`,
/// whose `mk()` answers a closure whose own return is a closure).
fn call_ret_ty(ctx: &LowerCtx, call: ExprId) -> Option<Type> {
    let Expr::Call { callee, .. } = ctx.ast.get_expr(call) else {
        return None;
    };
    let held = match ctx.ast.get_expr(*callee) {
        Expr::Ident(n) => match ctx.locals.get(n) {
            Some(li) => li.ty,
            None => {
                return ctx
                    .fn_table
                    .get(n)
                    .and_then(|f| ctx.signatures.get(f))
                    .copied();
            }
        },
        Expr::Call { .. } => call_ret_ty(ctx, *callee)?,
        _ => return None,
    };
    match held {
        Type::Closure(sig) | Type::FnSig(sig) => Some(ctx.fn_sigs[sig.0 as usize].1),
        _ => None,
    }
}

/// A class method read as a value is the prototype's method cell; a
/// struct's fn-typed field read is a Closure-repr slot.
fn member_yields_cell(ctx: &LowerCtx, init: ExprId, obj: ExprId, name: &str) -> bool {
    if crate::check_type_of_call::fn_face::is_method_value(ctx.expr_types, ctx.ast, init) {
        return true;
    }
    let Some(crate::check::Type::Struct(fields)) = ctx.expr_types.get(&obj) else {
        return false;
    };
    fields.iter().any(|(n, t)| {
        let t = match t {
            crate::check::Type::Nullable(inner, _) => inner.as_ref(),
            other => other,
        };
        n == name && matches!(t, crate::check::Type::Function(..))
    })
}

/// Both arms of a choice yield cells, or one does and the other is the
/// `null` / `undefined` literal (`d ? dbl : null` once `dbl` is wrapped):
/// a nullable cell. Or a method value beside a top-level function.
fn cell_arms(ctx: &LowerCtx, arms: [ExprId; 2]) -> bool {
    if method_value_beside_fn(ctx, arms) {
        return true;
    }
    arms.iter()
        .all(|&a| nullish(ctx, a) || init_yields_closure_cell(ctx, a))
        && arms.iter().any(|&a| !nullish(ctx, a))
}

/// The `null` / `undefined` literal, through a cast (`null as F | null`).
fn nullish(ctx: &LowerCtx, e: ExprId) -> bool {
    match ctx.ast.get_expr(ctx.peel_as_wrappers(e)) {
        Expr::Null => true,
        Expr::Ident(n) => n == "undefined",
        _ => false,
    }
}

/// An arm that hands out a cell itself: a null literal holds none, and
/// the other arm's repr is the join's.
fn cell_arm(ctx: &LowerCtx, e: ExprId) -> bool {
    !nullish(ctx, e) && init_yields_closure_cell(ctx, e)
}

/// A method value beside a static choice of top-level functions
/// (`c ? new C().m : g`): the method arm is its prototype cell, boxed,
/// and the join boxes the function arm as its fn object, so the slot
/// holds a cell whichever arm ran.
fn method_value_beside_fn(ctx: &LowerCtx, [a, b]: [ExprId; 2]) -> bool {
    let mv = |e| crate::check_type_of_call::fn_face::is_method_value(ctx.expr_types, ctx.ast, e);
    let f = |e| crate::ssa_lower_call_fn_cell::is_static_fn_choice(ctx, e);
    (mv(a) && f(b)) || (f(a) && mv(b))
}

/// A cell beside a static choice of top-level functions (`c ? h :
/// inc`): the join turns the function arm into its cell
/// (`ssa_lower_ternary::arm_box::fn_cell_join`).
fn fn_beside_cell(ctx: &LowerCtx, [a, b]: [ExprId; 2]) -> bool {
    let f = |e| crate::ssa_lower_call_fn_cell::is_static_fn_choice(ctx, e);
    let cell = |e| cell_arm(ctx, e);
    (cell(a) && f(b)) || (f(a) && cell(b))
}

/// `l ?? r`, `l || r` and `l && r` join in the left's slot: a cell on
/// the left holds one when the right is a cell too, or a top-level
/// function, which [`crate::ssa_lower_closure_canonical::lower_slot_arm`]
/// turns into its fn object there. A null literal on the left of `??`
/// or `||` short-circuits to the right, which alone decides (`null ||
/// inc` hands `inc` out).
fn left_cell_joins(ctx: &LowerCtx, l: ExprId, r: ExprId) -> bool {
    if nullish(ctx, l) {
        return init_yields_closure_cell(ctx, r);
    }
    let named = matches!(ctx.ast.get_expr(r), Expr::Ident(n)
        if !ctx.locals.contains_key(n) && ctx.fn_table.contains_key(&format!("__forward_{n}")));
    init_yields_closure_cell(ctx, l) && (named || init_yields_closure_cell(ctx, r))
}

//! `Expr::OptCall { callee, args }` lowering — `callee?.(args…)`
//! optional call (ES2020 §13.3.9, chunk 705). The OptChain sibling
//! owns `?.field`, OptIndex owns `?.[index]`; this file owns the
//! call shape.
//!
//! Same contract as the siblings: the callee evaluates exactly once;
//! a nullish callee short-circuits to an ANY_UNDEF box WITHOUT
//! evaluating the arguments (they lower inside the hit block); a
//! non-nullish non-callable callee is the runtime `__torajs_any_call`
//! catchable TypeError. Four callee routes, keyed off the checker
//! type (mirrors `check_type_of_misc::check_opt_call`):
//!
//! - **plain** (statically non-nullish) — `?.()` ≡ `()`: delegate to
//!   the regular Call dispatcher verbatim (`g?.(21)` on a closure
//!   binding rides the typed fast path, result keeps its concrete
//!   type).
//! - **Null / Undefined** — statically nullish: the callee lowers
//!   for side effects, the args never lower, the result is a
//!   constant ANY_UNDEF box.
//! - **Member callee on an `any` receiver** (chunk 709) — GetV-
//!   existence probe + `__torajs_any_method_call_opt`: builtin
//!   methods dispatch (`s.toUpperCase?.()`), no-such answers
//!   undefined, resolved non-callables throw. See
//!   [`lower_member_opt`].
//! - **Any** (non-Member callee) — NaN-box tag guard (shared
//!   `emit_nullish_cond`); the hit path packs the argv
//!   (`pack_any_argv` three-shape ledger) and dispatches
//!   `__torajs_any_call`.
//! - **Nullable** — raw ptr null guard; the hit path boxes the
//!   unwrapped value (borrow inc / owned transfer per the pack
//!   ledger) and dispatches `__torajs_any_call` (a non-closure
//!   inner, e.g. `Arr<Str> | null`, is its catchable TypeError). A
//!   bare function pointer is called through its signature instead.

use crate::ast::ExprId;
use crate::ssa::GlobalTarget;
use crate::ssa::{InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_any_method_call::pack_any_argv;
use crate::ssa_lower_optindex::emit_nullish_cond;

mod field;
mod fnsig;
mod guarded;
pub(crate) mod this;
use guarded::lower_guarded;

pub(crate) fn lower(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Operand {
    guarded_route(ctx, eid, callee, args, None).unwrap_or_else(|| {
        crate::ssa_lower_call_sibling_class_dispatch::lower_call(ctx, eid, callee, args)
    })
}

/// `o.m?.(args)` spelled as a member call (`OptChains::callee_calls`):
/// the callee guard when the callee's value can be nullish, `None`
/// when the callee is statically a method — then `?.()` is `()` and
/// the call is the plain member call.
pub(crate) fn try_lower_member(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    if ctx.ast.optchain.callee_calls.is_empty() || !ctx.ast.optchain.callee_calls.contains(&eid) {
        return None;
    }
    // the class-method rewrite left the method's name: nothing to test
    if matches!(
        ctx.ast.get_expr(callee),
        crate::ast::Expr::Ident(_) | crate::ast::Expr::UndefSlot(_)
    ) {
        return None;
    }
    let mut member = callee;
    while let crate::ast::Expr::As { expr, .. } = ctx.ast.get_expr(member) {
        member = *expr;
    }
    let recv = match ctx.ast.get_expr(member) {
        crate::ast::Expr::Member { obj, .. } | crate::ast::Expr::Index { obj, .. } => Some(*obj),
        _ => None,
    };
    guarded_route(ctx, eid, callee, args, recv)
}

/// The routes of an optional call whose callee can be nullish; `None`
/// for a statically non-nullish callee. `recv` is the base of a member
/// callee, the this value of the call.
fn guarded_route(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
    recv: Option<ExprId>,
) -> Option<Operand> {
    if let Some(op) = crate::ssa_lower_iface_opt::try_lower(ctx, eid, callee, args) {
        return Some(op);
    }
    // Chunk 709 — a Member callee on an `any` receiver dispatches
    // through the opt method-call runtime so builtin methods work
    // (`s.toUpperCase?.()` — a member READ answers undefined for
    // builtin names, chunk-521 boundary) with correct `this`-style
    // receiver dispatch and the ES no-such → undefined short-circuit.
    if let crate::ast::Expr::Member { obj, name } = ctx.ast.get_expr(callee)
        && matches!(ctx.expr_types.get(obj), Some(crate::check::Type::Any))
    {
        let (obj, name) = (*obj, name.clone());
        return Some(lower_member_opt(ctx, obj, &name, args));
    }
    if let Some(op) = field::try_lower(ctx, eid, callee, args) {
        return Some(op);
    }
    match ctx.expr_types.get(&callee) {
        Some(crate::check::Type::Null) | Some(crate::check::Type::Undefined) => {
            let v = ctx.lower_expr(callee);
            ctx.release_owned_temp(callee, &v);
            Some(emit_undef_box(ctx))
        }
        Some(crate::check::Type::Any) | Some(crate::check::Type::Nullable(_, _)) => {
            Some(lower_guarded(ctx, eid, callee, args, recv))
        }
        _ => None,
    }
}

/// `o.m?.(args…)` with `o: any` — GetV-existence probe, then the
/// opt method-call dispatch. ES §13.3.9 order: the receiver
/// evaluates once, the probe decides the branch (a nullish receiver
/// throws inside the probe; a nullish/absent property short-circuits
/// to undefined WITHOUT evaluating the args), and the hit path packs
/// the argv and dispatches `__torajs_any_method_call_opt` (a builtin
/// mid rides the id switch; a residual no-such answers undefined; a
/// resolved non-callable is the catchable TypeError).
fn lower_member_opt(ctx: &mut LowerCtx<'_>, obj: ExprId, name: &str, args: &[ExprId]) -> Operand {
    let mid = torajs_rc::any_method_id(name);
    let name_str = ctx.intern_string_literal(name);
    let recv = ctx.lower_expr(obj);
    // Rotation 550 — an owned receiver is live across the probe's
    // throw edge, the hit path's argument lowers and the dispatch;
    // park it until its release at the join.
    let recv_tok = ctx.park_owned_temp(obj, &recv);
    let res_slot = ctx.alloca_in_entry(Type::Any, Some("__optcall_m"));
    let exists = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.any_method_probe,
            vec![recv, Operand::ConstI64(mid), Operand::Value(name_str)],
        ),
        Type::I64,
        None,
    );
    // The probe records a catchable TypeError for a nullish
    // receiver (`o.m` evaluation throws per ES) — propagate before
    // branching.
    ctx.check_kernel();
    let cond = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(
            crate::ssa::IPred::Eq,
            Operand::Value(exists),
            Operand::ConstI64(0),
        ),
        Type::Bool,
        None,
    );
    let null_blk = ctx.f.add_block();
    let hit_blk = ctx.f.add_block();
    let after = ctx.f.add_block();
    let cb = ctx.cur_block;
    ctx.f.set_term(
        cb,
        Terminator::CondBr {
            cond: Operand::Value(cond),
            then_blk: null_blk,
            else_blk: hit_blk,
        },
    );
    ctx.cur_block = null_blk;
    let undef_box = emit_undef_box(ctx);
    ctx.f.append_void(
        null_blk,
        InstKind::Store(undef_box, Operand::Value(res_slot), 0),
    );
    ctx.f.set_term(null_blk, Terminator::Br(after));
    // Hit path — the args lower HERE (short-circuit never evaluates
    // them). recv_slot mirrors the plain method-call arm: an Ident
    // receiver rides its variable slot so growth-relocating methods
    // (push) write the fresh block pointer back.
    ctx.cur_block = hit_blk;
    ctx.proofs.enter_cond();
    let recv_slot = if let crate::ast::Expr::Ident(n) = ctx.ast.get_expr(obj) {
        if let Some(info) = ctx.locals.get(n) {
            Operand::Value(info.slot)
        } else if ctx.globals.contains_key(n) {
            let gname = n.clone();
            let gref = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::GlobalRef(GlobalTarget::Data(gname)),
                Type::Ptr,
                None,
            );
            Operand::Value(gref)
        } else {
            Operand::ConstPtrNull
        }
    } else {
        Operand::ConstPtrNull
    };
    let packed = pack_any_argv(ctx, args);
    let argv = packed.argv;
    let result = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.any_method_call_opt,
            vec![
                recv,
                Operand::ConstI64(mid),
                Operand::Value(name_str),
                recv_slot,
                Operand::Value(argv),
                Operand::ConstI64(args.len() as i64),
            ],
        ),
        Type::Any,
        None,
    );
    packed.release(ctx);
    // result is an OWNED Any already in hand — the throw path must
    // release it (mirrors the plain method-call arm).
    ctx.emit_throw_check_owned(None, Operand::Value(result), Type::Any);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(result), Operand::Value(res_slot), 0),
    );
    ctx.proofs.leave_cond();
    let hb = ctx.cur_block;
    ctx.f.set_term(hb, Terminator::Br(after));
    ctx.cur_block = after;
    ctx.unpark_owned_temp(recv_tok);
    ctx.release_owned_temp(obj, &recv);
    let r = ctx.f.append_inst(
        after,
        InstKind::Load(Type::Any, Operand::Value(res_slot), 0),
        Type::Any,
        None,
    );
    Operand::Value(r)
}

/// Constant `undefined` result box (spec: the short-circuit value is
/// undefined, not null).
fn emit_undef_box(ctx: &mut LowerCtx<'_>) -> Operand {
    let b = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BoxAny(5, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    Operand::Value(b)
}

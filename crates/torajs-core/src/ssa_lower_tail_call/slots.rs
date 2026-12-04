//! A tail call's arguments as argv slots.

use crate::ast::ExprId;
use crate::ssa::{ANY_SLOT_TAG_HEAP, BlockId, InstKind, Operand, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_any_argv::AnyArgv;
use crate::ssa_lower_any_method_call::lower_any_slot;

/// The arguments lowered as argv slots: `Ok` when none needs a release
/// after the call, else the ordinary packed argv over them.
pub(super) fn lower_slots(
    ctx: &mut LowerCtx<'_>,
    args: &[ExprId],
) -> Result<Vec<(Operand, bool)>, AnyArgv> {
    let mut slots = Vec::with_capacity(args.len());
    let mut parked = Vec::new();
    for &aid in args {
        let (v, owned) = lower_any_slot(ctx, aid);
        if owned {
            parked.push(ctx.push_throw_temp(v, Type::Any));
        }
        slots.push((v, owned));
    }
    if !slots
        .iter()
        .all(|&(v, owned)| needs_no_release(ctx, v, owned))
    {
        let argv = ctx.f.append_inst(
            BlockId(0),
            InstKind::AllocaBytes((args.len().max(1) * 8) as u64),
            Type::Ptr,
            Some("__amc_argv"),
        );
        store_slots(ctx, &slots, argv);
        let boxed = slots.iter().map(|&(v, owned)| owned.then_some(v)).collect();
        return Err(AnyArgv::parked(argv, boxed, parked));
    }
    for t in parked {
        ctx.pop_throw_temp(t);
    }
    Ok(slots)
}

pub(super) fn store_slots(ctx: &mut LowerCtx<'_>, slots: &[(Operand, bool)], argv: ValueId) {
    for (i, &(v, _)) in slots.iter().enumerate() {
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::Store(v, Operand::Value(argv), (i * 8) as u64),
        );
    }
}

/// Whether the slot holds nothing the site would release after the
/// call: an owned box of an immediate (any-lane arithmetic with an
/// immediate operand is a Number, or undefined with a throw pending,
/// §13.15.3) or of a static string literal, whose rc is a no-op, or a
/// borrowed site template object.
///
/// An `any` parameter the body borrows and never reassigns also
/// qualifies, as does one only a literal default writes (`forward`):
/// its holder is the first caller that did not leave its frame, which
/// every round of the chain passes it on from, since a tail call
/// passes on nothing else its frame would release.
fn needs_no_release(ctx: &LowerCtx<'_>, v: Operand, owned: bool) -> bool {
    let Operand::Value(x) = v else {
        return false;
    };
    let mut defs = (ctx.f.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .filter(|i| i.result == Some(x));
    let (Some(def), None) = (defs.next(), defs.next()) else {
        return false;
    };
    match &def.kind {
        InstKind::BoxAny(t, _) => *t != ANY_SLOT_TAG_HEAP,
        InstKind::BoxInt32(_) | InstKind::BoxF64(_) => true,
        InstKind::Call(f, a) if f.fid() == ctx.intrinsics.any_arith => {
            let imm = |i: usize| matches!(a.get(i), Some(Operand::ConstI64(t)) if *t != ANY_SLOT_TAG_HEAP);
            a.len() == 5 && (imm(1) || imm(3))
        }
        // a short string literal's NaN-boxed bytes
        InstKind::IntToPtr(Operand::ConstI64(_)) => true,
        InstKind::Call(f, a) if f.fid() == ctx.intrinsics.anyv_box_str_slot => {
            matches!(a.as_slice(), [Operand::Value(s)] if is_static_str(ctx, *s))
        }
        InstKind::Call(f, _) => !owned && f.fid() == ctx.intrinsics.template_object_end,
        InstKind::Load(Type::Any, Operand::Value(slot), 0) => {
            !owned && ctx.temps.tail.params.contains(slot)
        }
        _ => false,
    }
}

fn is_static_str(ctx: &LowerCtx<'_>, s: ValueId) -> bool {
    (ctx.f.blocks.iter())
        .flat_map(|b| b.insts.iter())
        .find(|i| i.result == Some(s))
        .is_some_and(|i| matches!(i.kind, InstKind::StaticStrRef(_)))
}

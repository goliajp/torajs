//! The entry a tail call enters, resolved at run time.

use crate::ssa::{InstKind, Operand, TAIL_ENTRY_OWN_SYM, TAIL_ENTRY_SYM, Type};
use crate::ssa_lower::LowerCtx;

/// The entry the call enters: the resolver's answer for `recv`, the
/// owned copy's resolver when the site holds `recv` and the function
/// it sits in has an owned copy (`ssa_lower_tail_call::own`).
pub(super) fn resolve_entry(
    ctx: &mut LowerCtx<'_>,
    recv: Operand,
    argc: i64,
    owned: bool,
) -> Operand {
    let copy = if owned { own_addrs(ctx) } else { None };
    let (sym, mut params, mut args) = match copy {
        Some((body, entry)) => (
            TAIL_ENTRY_OWN_SYM,
            vec![Type::Ptr, Type::Ptr],
            vec![body, entry],
        ),
        None => (
            TAIL_ENTRY_SYM,
            vec![Type::I64],
            vec![Operand::ConstI64(owned as i64)],
        ),
    };
    params.splice(0..0, [Type::Any, Type::I64]);
    args.splice(0..0, [recv, Operand::ConstI64(argc)]);
    let resolver = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(sym.into()),
        Type::Ptr,
        None,
    );
    let resolve = crate::ssa_lower::intern_fn_sig(ctx.fn_sigs, params, Type::Ptr);
    let entry = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::CallIndirect(
            crate::ssa::IndirectTag::transitional_rt(),
            resolve,
            Operand::Value(resolver),
            args,
        ),
        Type::Ptr,
        None,
    );
    Operand::Value(entry)
}

/// The addresses the owned-copy resolvers take: the function the site
/// sits in and its copy's entry, when it has one.
pub(super) fn own_addrs(ctx: &mut LowerCtx<'_>) -> Option<(Operand, Operand)> {
    let own = ctx.scans.tail_own.of(&ctx.f.name)?;
    let body = *ctx.fn_table.get(&ctx.f.name)?;
    let mut addr = |fid| {
        let v = ctx
            .f
            .append_inst(ctx.cur_block, InstKind::FnAddr(fid), Type::Ptr, None);
        Operand::Value(v)
    };
    Some((addr(body), addr(own.entry)))
}

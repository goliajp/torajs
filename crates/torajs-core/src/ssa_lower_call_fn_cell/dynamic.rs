//! The fn object of a bare function value whose origin is not known
//! while compiling: the function a pointer points at is only found at
//! run time, by its code address.

use crate::ssa::{BlockId, FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// The fn object (+1) of the top-level function `op`, a bare code
/// address, points at, typed `ty` (the closure slot it goes into, by
/// default the closure of the pointer's own signature).
///
/// A cell already minted is bound to its function's address in the
/// fnprops table. On a miss the address is compared with every
/// function that has a shell, and the matching one's cell is minted
/// there, so the value reads of a function pay nothing for the few
/// sites that reach here. A function no site minted a shell for (one
/// that only ever travels through bare-pointer parameters on its way
/// here) has no object to answer: that miss raises a TypeError rather
/// than handing on a pointer that is not a cell.
pub(crate) fn dynamic_fn_value_cell(
    ctx: &mut LowerCtx<'_>,
    ty: Option<Type>,
    op: Operand,
) -> Operand {
    let cell = dynamic_fn_value_cell_borrowed(ctx, ty, op);
    ctx.emit_rc_inc(cell);
    cell
}

/// [`dynamic_fn_value_cell`] borrowed: the cell's one permanent stake
/// is its `__fncell_*` slot's, so a consumer that only reads the value
/// takes none.
pub(crate) fn dynamic_fn_value_cell_borrowed(
    ctx: &mut LowerCtx<'_>,
    ty: Option<Type>,
    op: Operand,
) -> Operand {
    let Type::FnSig(sig) = ctx.operand_ty(&op) else {
        panic!("ssa-lower: dynamic_fn_value_cell expects a bare function value");
    };
    let ty = ty.unwrap_or(Type::Closure(sig));
    let slot = ctx.alloca_in_entry(ty, Some("__dyn_fncell"));
    let lookup = InstKind::Call(ctx.intrinsics.fnprops_cell, vec![op]);
    let bound = ctx.f.append_inst(ctx.cur_block, lookup, ty, None);
    let store = InstKind::Store(Operand::Value(bound), Operand::Value(slot), 0);
    ctx.f.append_void(ctx.cur_block, store);
    let unbound = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Eq, Operand::Value(bound), Operand::ConstPtrNull),
        Type::Bool,
        None,
    );
    let scan_blk = ctx.f.add_block();
    let join_blk = ctx.f.add_block();
    branch(ctx, Operand::Value(unbound), scan_blk, join_blk);
    ctx.cur_block = scan_blk;
    for (target, shell, shell_fid) in shells(ctx) {
        let addr = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::FnAddr(target),
            Type::FnSig(sig),
            None,
        );
        let eq = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::ICmp(IPred::Eq, op, Operand::Value(addr)),
            Type::Bool,
            None,
        );
        let hit_blk = ctx.f.add_block();
        let next_blk = ctx.f.add_block();
        branch(ctx, Operand::Value(eq), hit_blk, next_blk);
        ctx.cur_block = hit_blk;
        mint_into(ctx, &shell, shell_fid, slot, join_blk);
        ctx.cur_block = next_blk;
    }
    let msg = ctx.intern_string_literal("function value has no function object");
    let raiser = ctx.intrinsics.throw_type_error_str;
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(raiser, vec![Operand::Value(msg)]),
    );
    ctx.emit_throw_check(None);
    // the flag was just raised, so the check always leaves
    ctx.f.set_term(ctx.cur_block, Terminator::Unreachable);
    ctx.cur_block = join_blk;
    let load = InstKind::Load(ty, Operand::Value(slot), 0);
    Operand::Value(ctx.f.append_inst(ctx.cur_block, load, ty, None))
}

/// Every top-level function with a shell, as (function, shell, shell
/// id), in name order so the emitted chain does not depend on hashing.
fn shells(ctx: &LowerCtx<'_>) -> Vec<(FuncId, String, FuncId)> {
    let mut out: Vec<(FuncId, String, FuncId)> = (ctx.fn_table.iter())
        .filter_map(|(name, &shell_fid)| {
            let target = *ctx.fn_table.get(crate::ast::shell_target(name)?)?;
            Some((target, name.clone(), shell_fid))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Mint (or load) the cell of `shell` into `slot`, then join.
fn mint_into(ctx: &mut LowerCtx<'_>, shell: &str, fid: FuncId, slot: ValueId, join: BlockId) {
    let closure_ty = crate::ssa_lower_closure::closure_value_ty(ctx, shell);
    let cell = crate::ssa_lower_closure_canonical::canonical_cell(ctx, shell, fid, closure_ty);
    let store = InstKind::Store(cell, Operand::Value(slot), 0);
    ctx.f.append_void(ctx.cur_block, store);
    ctx.f.set_term(ctx.cur_block, Terminator::Br(join));
}

fn branch(ctx: &mut LowerCtx<'_>, cond: Operand, then_blk: BlockId, else_blk: BlockId) {
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        },
    );
}

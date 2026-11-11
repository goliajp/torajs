//! A source accessor a delete of the program can reach. Moved out of
//! [`super`] whole.

use crate::ast::{ExprId, PropKey};
use crate::ssa::{BinOp, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

use super::prev_as_any;

/// The contribution of the source accessor `name` (getter slot at
/// `off`, signature `sig`) that a delete of the program can reach, as
/// an owned `any`. §7.3.25 CopyDataProperties copies only the keys the
/// source owns: a deleted member contributes nothing, so the earlier
/// member's value stays (or the key stays absent, recorded in `absent`
/// as for an optional member); a data property a store after the delete
/// created contributes its value; a live accessor its getter's answer.
pub(super) fn deletable_getter(
    ctx: &mut LowerCtx<'_>,
    (src_eid, src, before): (ExprId, Operand, &[(PropKey, ExprId)]),
    (name, off, sig): (&PropKey, u64, crate::ssa::SigId),
    (field_tys, field_vals): (&mut Vec<(PropKey, Type)>, &mut Vec<Operand>),
    absent: &mut Vec<(PropKey, Operand)>,
) -> Operand {
    use crate::ssa_lower_member_obj_field::deleted_accessor as del;
    let prev = field_tys.iter().position(|(k, _)| k == name);
    let prev = prev.map(|pos| prev_as_any(ctx, before, name, (field_tys[pos].1, field_vals[pos])));
    let kept = prev.unwrap_or_else(|| crate::ssa_lower_object_lit::absent::any_undef(ctx));
    let slot = ctx.alloca_in_entry(Type::Any, Some("__spread_field"));
    let lacks_slot = ctx.alloca_in_entry(Type::I64, Some("__spread_lacks"));
    let blk = ctx.cur_block;
    ctx.f
        .append_void(blk, InstKind::Store(kept, Operand::Value(slot), 0));
    let zero = Operand::ConstI64(0);
    ctx.f
        .append_void(blk, InstKind::Store(zero, Operand::Value(lacks_slot), 0));
    let gone = del::branch_gone(ctx, src, &name.lossy());
    let deleted_blk = ctx.f.add_block();
    let replaced_blk = ctx.f.add_block();
    let done = ctx.f.add_block();
    let is_deleted = ctx.f.append_inst(
        gone.gone_blk,
        InstKind::ICmp(IPred::Eq, gone.state, Operand::ConstI64(del::STATE_DELETED)),
        Type::Bool,
        None,
    );
    ctx.f.set_term(
        gone.gone_blk,
        Terminator::CondBr {
            cond: Operand::Value(is_deleted),
            then_blk: deleted_blk,
            else_blk: replaced_blk,
        },
    );
    let one = Operand::ConstI64(1);
    ctx.f.append_void(
        deleted_blk,
        InstKind::Store(one, Operand::Value(lacks_slot), 0),
    );
    ctx.f.set_term(deleted_blk, Terminator::Br(done));

    ctx.cur_block = replaced_blk;
    if let Some(v) = prev {
        ctx.emit_drop_value(v, Type::Any);
    }
    let v = del::own_value(ctx, src, gone.name_str);
    let blk = ctx.cur_block;
    ctx.f
        .append_void(blk, InstKind::Store(v, Operand::Value(slot), 0));
    ctx.f.set_term(blk, Terminator::Br(done));

    ctx.cur_block = gone.own_blk;
    if let Some(v) = prev {
        ctx.emit_drop_value(v, Type::Any);
    }
    // the getter's answer is owned
    let lane = crate::ssa_lower_call_struct_method_dispatch::objlit_slot::emit_getter_call;
    let v = lane(ctx, Some(src_eid), src, off, sig);
    let v = del::box_getter_answer(ctx, v);
    let blk = ctx.cur_block;
    ctx.f
        .append_void(blk, InstKind::Store(v, Operand::Value(slot), 0));
    ctx.f.set_term(blk, Terminator::Br(done));

    ctx.cur_block = done;
    let lacks = ctx.f.append_inst(
        done,
        InstKind::Load(Type::I64, Operand::Value(lacks_slot), 0),
        Type::I64,
        None,
    );
    match prev {
        None => absent.push((name.clone(), Operand::Value(lacks))),
        Some(_) => {
            if let Some(entry) = absent.iter_mut().find(|(n, _)| n == name) {
                let both = ctx.f.append_inst(
                    done,
                    InstKind::BinOp(BinOp::And, entry.1, Operand::Value(lacks)),
                    Type::I64,
                    None,
                );
                entry.1 = Operand::Value(both);
            }
        }
    }
    let v = ctx.f.append_inst(
        done,
        InstKind::Load(Type::Any, Operand::Value(slot), 0),
        Type::Any,
        None,
    );
    Operand::Value(v)
}

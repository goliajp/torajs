//! The adapter's result: the body's typed return boxed into an
//! `AnyValue` (split out of `build`).

use crate::ssa::{self, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower_undef_f64_source::F64_UNDEF_SENTINEL_BITS;

use super::BoxedEntryIntrinsics;

/// Box the body's typed return into the adapter's `AnyValue` result;
/// a void body (`r` is `None`) answers `undefined`.
///
/// `ret_undef`: the body can answer `undefined` through its F64 slot
/// (it is on the fall-through table), so that slot may hold the F64
/// undefined sentinel, which must cross as `undefined` rather than as
/// a NaN box.
///
/// The heap arm is where a TYPED ARRAY has to declare its element
/// kind: the cell crosses into the any world here, and without the
/// stamp every slot an any-lane reader touches decodes as a NaN box
/// (RFC 20260823-proxy-substrate 刀 4b).
pub(super) fn box_return(
    f: &mut ssa::Function,
    entry: &mut ssa::BlockId,
    r: Option<ssa::ValueId>,
    ret_ty: Type,
    intr: &BoxedEntryIntrinsics,
    ret_arr_kind: Option<i64>,
    ret_undef: bool,
) -> ssa::ValueId {
    let Some(r) = r else {
        return f.append_inst(
            *entry,
            InstKind::Call(
                intr.any_box,
                vec![Operand::ConstI64(5), Operand::ConstI64(0)],
            ),
            Type::Any,
            None,
        );
    };
    match ret_ty {
        Type::Any => r,
        Type::F64 => {
            let bits = f.append_inst(
                *entry,
                InstKind::BitCastF64ToI64(Operand::Value(r)),
                Type::I64,
                None,
            );
            if ret_undef {
                return box_f64_or_undef(f, entry, bits, intr);
            }
            f.append_inst(
                *entry,
                InstKind::Call(
                    intr.any_box,
                    vec![Operand::ConstI64(3), Operand::Value(bits)],
                ),
                Type::Any,
                None,
            )
        }
        Type::Bool => {
            let z = f.append_inst(
                *entry,
                InstKind::ZExtBoolToI64(Operand::Value(r)),
                Type::I64,
                None,
            );
            f.append_inst(
                *entry,
                InstKind::Call(intr.any_box, vec![Operand::ConstI64(1), Operand::Value(z)]),
                Type::Any,
                None,
            )
        }
        Type::I64 | Type::I32 => f.append_inst(
            *entry,
            InstKind::Call(intr.any_box, vec![Operand::ConstI64(2), Operand::Value(r)]),
            Type::Any,
            None,
        ),
        // A string slot spells undefined with its own sentinel cell;
        // the slot box maps it to `undefined` (a live Str transfers
        // its +1 through the box like the heap arm below).
        Type::Str => f.append_inst(
            *entry,
            InstKind::Call(intr.anyv_box_str_slot, vec![Operand::Value(r)]),
            Type::Any,
            None,
        ),
        // Heap-typed returns arrive +1 owned; the box transfers
        // that reference to the returned AnyValue.
        _ => {
            // A TYPED array crossing into the any world carries
            // its element-kind chain, or every slot the any lane
            // reads decodes as a NaN box (RFC 20260823 刀 4b).
            if let Some(chain) = ret_arr_kind {
                f.append_void(
                    *entry,
                    InstKind::Call(
                        intr.arr_mark_kind,
                        vec![Operand::Value(r), Operand::ConstI64(chain)],
                    ),
                );
            }
            f.append_inst(
                *entry,
                InstKind::Call(intr.any_box, vec![Operand::ConstI64(4), Operand::Value(r)]),
                Type::Any,
                None,
            )
        }
    }
}

/// Box an F64 that may be the undefined sentinel: `undefined` for the
/// sentinel bits, the number box otherwise. Leaves `entry` at the
/// merge block.
fn box_f64_or_undef(
    f: &mut ssa::Function,
    entry: &mut ssa::BlockId,
    bits: ssa::ValueId,
    intr: &BoxedEntryIntrinsics,
) -> ssa::ValueId {
    let is_undef = f.append_inst(
        *entry,
        InstKind::ICmp(
            IPred::Eq,
            Operand::Value(bits),
            Operand::ConstI64(F64_UNDEF_SENTINEL_BITS as i64),
        ),
        Type::Bool,
        None,
    );
    let slot = f.append_inst(
        ssa::BlockId(0),
        InstKind::Alloca(Type::Any),
        Type::Ptr,
        None,
    );
    let undef_blk = f.add_block();
    let num_blk = f.add_block();
    let merge = f.add_block();
    f.set_term(
        *entry,
        Terminator::CondBr {
            cond: Operand::Value(is_undef),
            then_blk: undef_blk,
            else_blk: num_blk,
        },
    );
    for (blk, tag, payload) in [
        (undef_blk, 5, Operand::ConstI64(0)),
        (num_blk, 3, Operand::Value(bits)),
    ] {
        let v = f.append_inst(
            blk,
            InstKind::Call(intr.any_box, vec![Operand::ConstI64(tag), payload]),
            Type::Any,
            None,
        );
        f.append_void(
            blk,
            InstKind::Store(Operand::Value(v), Operand::Value(slot), 0),
        );
        f.set_term(blk, Terminator::Br(merge));
    }
    *entry = merge;
    f.append_inst(
        merge,
        InstKind::Load(Type::Any, Operand::Value(slot), 0),
        Type::Any,
        None,
    )
}

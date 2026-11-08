//! The argv an adapter reads its positional slots from when the body
//! has more fixed parameters than every caller guarantees readable.
//!
//! A caller hands at least [`MAX_BOXED_PARAMS`] readable slots (the
//! ones past argc undefined-padded) and, beyond that, exactly argc.
//! A body with more positional slots reads them off a frame-local
//! copy: the guaranteed slots copied as they are, each later one
//! copied when the call supplied it and `undefined` otherwise — a
//! missing argument binds undefined (§10.2.1.3). The hidden argv slot,
//! the rest window and the twin hand-off keep the caller's argv.

use super::MAX_BOXED_PARAMS;
use crate::ssa::{self, BlockId, IPred, InstKind, Operand, Terminator, Type, ValueId};

/// The argv the positional reads of `slots` slots go through, and the
/// block the adapter continues in; `argv` itself when the guaranteed
/// slots cover them.
pub(super) fn positional_argv(
    f: &mut ssa::Function,
    mut entry: BlockId,
    argv: ValueId,
    argc: ValueId,
    slots: usize,
) -> (BlockId, ValueId) {
    if slots <= MAX_BOXED_PARAMS {
        return (entry, argv);
    }
    let wide = f.append_inst(
        BlockId(0),
        InstKind::AllocaBytes((slots * 8) as u64),
        Type::Ptr,
        Some("__boxed_wide_argv"),
    );
    let copy = |f: &mut ssa::Function, blk: BlockId, k: usize| {
        let v = f.append_inst(
            blk,
            InstKind::Load(Type::Any, Operand::Value(argv), (k * 8) as u64),
            Type::Any,
            None,
        );
        f.append_void(
            blk,
            InstKind::Store(Operand::Value(v), Operand::Value(wide), (k * 8) as u64),
        );
    };
    for k in 0..MAX_BOXED_PARAMS {
        copy(f, entry, k);
    }
    let undef = f.append_inst(
        entry,
        InstKind::BoxAny(5, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    for k in MAX_BOXED_PARAMS..slots {
        f.append_void(
            entry,
            InstKind::Store(Operand::Value(undef), Operand::Value(wide), (k * 8) as u64),
        );
        let supplied = f.append_inst(
            entry,
            InstKind::ICmp(
                IPred::Ult,
                Operand::ConstI64(k as i64),
                Operand::Value(argc),
            ),
            Type::Bool,
            None,
        );
        let (then_blk, join) = (f.add_block(), f.add_block());
        f.set_term(
            entry,
            Terminator::CondBr {
                cond: Operand::Value(supplied),
                then_blk,
                else_blk: join,
            },
        );
        copy(f, then_blk, k);
        f.set_term(then_blk, Terminator::Br(join));
        entry = join;
    }
    (entry, wide)
}

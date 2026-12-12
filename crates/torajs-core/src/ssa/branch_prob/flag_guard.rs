//! Rule 3, the header flag guard: a test of bits in a heap cell's
//! refcount-and-flags word, and which arm of one is the slow path.

use crate::ssa::{BinOp, BlockId, IPred, InstKind, Operand, Terminator};

use super::defs::{Defs, value_def};
use super::{Arms, is_const};

/// Bytes of the refcount-and-flags word at the head of every heap cell.
const FLAGS_WORD_BYTES: u64 = 8;

/// The type tag's bits in the refcount-and-flags word.
const TYPE_TAG_BITS: u64 = 0xFFFF << (8 * std::mem::offset_of!(torajs_abi::HeapHeader, type_tag));

/// `icmp eq|ne (and (load p +off), MASK), K` — a test of header bits —
/// or `icmp eq|ne (xor (and (load p +off), MASK), C), K`, the same test
/// with its constant folded into a register cell.
pub(super) fn is_flag_guard(cond: &InstKind, defs: &Defs) -> bool {
    let InstKind::ICmp(IPred::Ne | IPred::Eq, masked, k) = cond else {
        return false;
    };
    // a guard on the 32-bit flags half (a field store's frozen / exotic
    // test) spells its mask and constant as i32
    if !is_const(k, defs) && !matches!(k, Operand::ConstI32(_)) {
        return false;
    }
    let masked = match value_def(masked, defs) {
        Some(InstKind::BinOp(BinOp::Xor, m, Operand::ConstI64(_))) => m,
        _ => masked,
    };
    let Some(InstKind::BinOp(BinOp::And, word, Operand::ConstI64(_) | Operand::ConstI32(_))) =
        value_def(masked, defs)
    else {
        return false;
    };
    let Some(InstKind::Load(_, p, off)) = value_def(word, defs) else {
        return false;
    };
    // a typed slot mem2reg left in place also loads at offset 0; an
    // `alloca_bytes` may be a stack-promoted cell with a real header
    *off < FLAGS_WORD_BYTES && !matches!(value_def(p, defs), Some(InstKind::Alloca(_)))
}

/// A header test whose mask is the type tag alone: it asks what kind
/// of cell this is, and a kind is no slow-path bit.
pub(super) fn is_kind_test(cond: &InstKind, defs: &Defs) -> bool {
    let InstKind::ICmp(_, masked, _) = cond else {
        return false;
    };
    let Some(InstKind::BinOp(BinOp::And, word, mask)) = value_def(masked, defs) else {
        return false;
    };
    let mask = match mask {
        Operand::ConstI64(m) => *m as u64,
        Operand::ConstI32(m) => u64::from(*m as u32),
        _ => return false,
    };
    let Some(InstKind::Load(_, _, off)) = value_def(word, defs) else {
        return false;
    };
    // a wider mask (the 64-bit read at +4 that also tests the class
    // tag) must not lose its high bits to the shift
    let s = 8 * *off;
    *off < FLAGS_WORD_BYTES && (mask << s) >> s == mask && mask << s == TYPE_TAG_BITS
}

impl Arms<'_, '_> {
    /// The arm of a header flag guard neither arm of which calls that
    /// only tests again in front of a call: no call or store of its own,
    /// and a branch exactly one arm of which calls (an `any[]` read's
    /// slot-hole arm, behind the dense test).
    pub(super) fn guard_arm(&self, t: BlockId, e: BlockId) -> Option<BlockId> {
        let guards = |b: BlockId| {
            let block = &self.func.blocks[self.blocks[b.0 as usize]];
            let pure = block.insts.iter().all(|i| {
                !matches!(
                    i.kind,
                    InstKind::Call(..)
                        | InstKind::CallIndirect(..)
                        | InstKind::RcDecAny(_)
                        | InstKind::Store(..)
                )
            });
            match block.term {
                Terminator::CondBr {
                    then_blk, else_blk, ..
                } => pure && self.calls(then_blk) != self.calls(else_blk),
                _ => false,
            }
        };
        if self.calls(t) || self.calls(e) {
            return None;
        }
        match (guards(t), guards(e)) {
            (true, false) => Some(t),
            (false, true) => Some(e),
            _ => None,
        }
    }
}

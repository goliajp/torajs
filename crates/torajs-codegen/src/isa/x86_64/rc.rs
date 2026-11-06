//! Inline refcount retain: `InstKind::RcInc` / `InstKind::RcIncAny`,
//! and the heap header's bits both directions read.
//!
//! ```text
//!     test  p, p ; jz done
//!     test  byte [p + 6], STATIC ; jnz done
//!     add   dword [p], 1
//! done:
//! ```
//!
//! `HeapHeader::inc_ref` with the null check the runtime helper does.
//! The count is added as 32 bits, so it wraps at 2^32 like the
//! runtime's `u32` and never carries into the tag / flags half. A
//! static cell is never written: string literals live in read-only
//! memory. `RcIncAny` puts the NaN-box cell test in front, so
//! immediates fall through untouched:
//!
//! ```text
//!     mov   rcx, p ; shr rcx, 48 ; jnz done   ; numbers, ShortStr
//!     bt    p, 1 ; jc done                     ; sentinels
//! ```

use core::mem::offset_of;

use torajs_abi::{FLAG_BUFFERED, FLAG_STATIC_LITERAL, HeapHeader};
use torajs_core::ssa::Operand;
use torajs_x86::{Cond, Gpr as X, Mem, add32_mi, bt_ri, mov_rr, shr_ri, test_rr, test8_mi};

use super::frame::put;
use super::operand::{LHS, RHS, gpr_in, seq, unless};
use crate::regalloc::Assignment;

const _: () = assert!(offset_of!(HeapHeader, refcount) == 0);
const FLAGS: usize = offset_of!(HeapHeader, flags);
pub(super) const TYPE_TAG: i32 = offset_of!(HeapHeader, type_tag) as i32;

// the flag bits as bits of the header read as one little-endian u64
const fn header_bit(flag: u16) -> u8 {
    (FLAGS * 8) as u8 + flag.trailing_zeros() as u8
}
pub(super) const STATIC_BIT: u8 = header_bit(FLAG_STATIC_LITERAL);
pub(super) const BUFFERED_BIT: u8 = header_bit(FLAG_BUFFERED);
// torajs-str's FLAG_SUBSTR_INLINE: flags bit 0 on a Str cell, whose
// release drops the parent string rather than the cell itself
pub(super) const SUBSTR_INLINE_BIT: u8 = (FLAGS * 8) as u8;

// the static flag in the flags' low byte, so one byte test reads it
const _: () = assert!(FLAG_STATIC_LITERAL < 0x100);
const STATIC_MASK: u8 = FLAG_STATIC_LITERAL as u8;

// NaN-box cell test (`torajs_abi::nanbox::is_cell`): every non-cell
// encoding sets a bit in the top 16 or TAG_BIT_TYPE_OTHER
pub(super) const NON_CELL_TOP_SHIFT: u8 = torajs_abi::nanbox::TOP_16_MASK.trailing_zeros() as u8;
pub(super) const TAG_BIT_TYPE_OTHER_BIT: u8 =
    torajs_abi::nanbox::TAG_BIT_TYPE_OTHER.trailing_zeros() as u8;

/// `rc_inc ptr`.
pub(super) fn inc(code: &mut Vec<u8>, ptr: &Operand, alloc: &Assignment) {
    if matches!(ptr, Operand::ConstPtrNull) {
        return;
    }
    let p = gpr_in(code, ptr, LHS, alloc);
    code.extend(inc_cell(p));
}

/// `rc_inc_any v`.
pub(super) fn inc_any(code: &mut Vec<u8>, v: &Operand, alloc: &Assignment) {
    let Operand::Value(_) = v else {
        // constants are immediates or null: nothing to retain
        return;
    };
    let p = gpr_in(code, v, LHS, alloc);
    let mut sentinel = seq(&[bt_ri(p, TAG_BIT_TYPE_OTHER_BIT)]);
    unless(&mut sentinel, Cond::B, &inc_cell(p));
    put(code, mov_rr(RHS, p));
    put(code, shr_ri(RHS, NON_CELL_TOP_SHIFT));
    unless(code, Cond::Ne, &sentinel);
}

/// The null and static tests and the add both forms end with; every
/// branch lands just past the add.
fn inc_cell(p: X) -> Vec<u8> {
    let add = seq(&[add32_mi(Mem::base(p), 1)]);
    let mut not_static = seq(&[test8_mi(Mem::base_disp(p, FLAGS as i32), STATIC_MASK)]);
    unless(&mut not_static, Cond::Ne, &add);
    let mut cell = seq(&[test_rr(p, p)]);
    unless(&mut cell, Cond::E, &not_static);
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_bits() {
        assert_eq!(STATIC_BIT, 50);
        assert_eq!(BUFFERED_BIT, 53);
        assert_eq!(SUBSTR_INLINE_BIT, 48);
        assert_eq!((FLAGS, TYPE_TAG, STATIC_MASK), (6, 4, 4));
    }

    // the emitted test (`v >> 48 == 0 && bit 1 clear && v != 0`) must
    // answer what the runtime helper answers
    #[test]
    fn cell_test_matches_the_runtime_predicate() {
        let emitted = |v: u64| {
            v >> NON_CELL_TOP_SHIFT == 0 && v & (1 << TAG_BIT_TYPE_OTHER_BIT) == 0 && v != 0
        };
        for v in [
            0u64,
            0x0000_0001_0000_1000,
            0x0000_0001_0000_1002,
            0x0001_0000_0000_0041,
            0xFFFE_0000_0000_0005,
            0x0007_FF00_0000_0000,
            0x0000_0000_0000_000A,
            u64::MAX,
        ] {
            assert_eq!(emitted(v), torajs_abi::nanbox::is_cell(v), "{v:#x}");
        }
    }
}

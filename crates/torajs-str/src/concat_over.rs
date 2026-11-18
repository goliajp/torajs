//! `xs[i] = a + b` stored straight away — the concat kernels that also
//! do the store into a string array slot, so the old value the store
//! releases can take the result.
//!
//! The plain sequence is a fresh cell for the concat, then the store:
//! read the slot's old value, release it, write the fresh cell. When
//! nobody else holds the old cell, the release would hand its block back
//! to the pool and the concat could have taken it. These kernels write
//! the result over the old cell instead, under the same uniqueness and
//! size gate [`crate::assign_view`] overwrites a slot under, and leave
//! the slot as it is.
//!
//! The compiler calls one where the concat's result goes, with nothing
//! observable in between, to a store that skips every check when the
//! array header's check bits read zero (`torajs-egraph`'s
//! `str_append::over`). Those bits are the `guard` argument: non-zero
//! means the store takes its checked path, so the kernel only concats
//! and the caller stores as before. Zero means the kernel stores, and
//! the answer is the cell the slot now holds, which the caller only
//! borrows.

use core::ptr;

use torajs_rc::HeapHeader;

use crate::append::is_solely_ours;
use crate::concat::__torajs_str_concat;
use crate::concat_lit::__torajs_str_concat_lit;
use crate::join::Side;
use crate::layout::{
    STR_DATA_OFF, STR_FLAG_HAS_CAPACITY, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1, STR_LEN_OFF,
    STR_PAD_OFF, packed_header_init, pool_class_of,
};
use crate::lit_meta::{LAND_MAX, land_short, lit_flags, lit_len};
use crate::pool::class_tag;
use crate::str_drop::__torajs_str_drop;

/// `xs[idx] = a + <literal>` on the array data at `base`, as the module
/// doc lays out.
///
/// # Safety
///
/// `a` and `bits` / `meta` are as [`__torajs_str_concat_lit`] takes
/// them. When `guard` is zero, `base` is the data of a string array
/// whose slot `idx` exists and holds null or a Str the slot owns one
/// reference to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_concat_lit_over(
    base: *mut u8,
    idx: u64,
    guard: u64,
    a: *const u8,
    bits: u64,
    meta: u64,
) -> *mut u8 {
    if guard != 0 {
        return unsafe { __torajs_str_concat_lit(a, bits, meta) };
    }
    unsafe {
        let slot = base.add((idx as usize) << 3) as *mut *mut u8;
        let old = slot.read();
        if !old.is_null()
            && !a.is_null()
            && !ptr::eq(old, a)
            && plain_sole(old)
            && overwrite_lit(old, Side::of_str(a), bits, meta)
        {
            return old;
        }
        store_fresh_lit(slot, old, a, bits, meta)
    }
}

/// `xs[idx] = a + b` on the array data at `base`, as the module doc
/// lays out.
///
/// # Safety
///
/// `a` and `b` are as [`__torajs_str_concat`] takes them; `base`,
/// `idx` and `guard` as [`__torajs_str_concat_lit_over`] takes them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_concat_over(
    base: *mut u8,
    idx: u64,
    guard: u64,
    a: *const u8,
    b: *const u8,
) -> *mut u8 {
    if guard != 0 {
        return unsafe { __torajs_str_concat(a, b) };
    }
    unsafe {
        let slot = base.add((idx as usize) << 3) as *mut *mut u8;
        let old = slot.read();
        if !old.is_null()
            && !a.is_null()
            && !b.is_null()
            && !ptr::eq(old, a)
            && !ptr::eq(old, b)
            && plain_sole(old)
            && overwrite_join(old, Side::of_str(a), Side::of_str(b))
        {
            return old;
        }
        store_fresh_join(slot, old, a, b)
    }
}

/// The store [`__torajs_str_concat_lit_over`] makes when the old cell
/// cannot take the result: a fresh cell into the slot, the old value
/// released. Out of line, so the overwrite stays a leaf that needs no
/// frame.
///
/// # Safety
///
/// `slot` owns one reference to `old` (or holds null); the rest as
/// [`__torajs_str_concat_lit`] takes it.
#[inline(never)]
unsafe fn store_fresh_lit(
    slot: *mut *mut u8,
    old: *mut u8,
    a: *const u8,
    bits: u64,
    meta: u64,
) -> *mut u8 {
    unsafe {
        let r = __torajs_str_concat_lit(a, bits, meta);
        slot.write(r);
        __torajs_str_drop(old);
        r
    }
}

/// [`store_fresh_lit`] for [`__torajs_str_concat_over`].
///
/// # Safety
///
/// `slot` owns one reference to `old` (or holds null); `a` and `b` as
/// [`__torajs_str_concat`] takes them.
#[inline(never)]
unsafe fn store_fresh_join(
    slot: *mut *mut u8,
    old: *mut u8,
    a: *const u8,
    b: *const u8,
) -> *mut u8 {
    unsafe {
        let r = __torajs_str_concat(a, b);
        slot.write(r);
        __torajs_str_drop(old);
        r
    }
}

/// Whether nobody else holds the cell `old` and it records no capacity:
/// asked first, so a slot whose old value is shared falls through to
/// the fresh-cell path after one header read.
///
/// # Safety
///
/// `old` is a valid Str block.
#[inline(always)]
unsafe fn plain_sole(old: *const u8) -> bool {
    let header = unsafe { &*(old as *const HeapHeader) };
    unsafe { is_solely_ours(header) && header.flags & STR_FLAG_HAS_CAPACITY == 0 }
}

/// The capacity slot of a [`plain_sole`] cell `old` when its block is
/// of the pool class a payload of `need` bytes falls in: the size
/// `free` hands back for a cell is the class its length implies (the
/// gate [`crate::assign_view`] writes under, narrowed to cells without
/// a recorded capacity, which keep the fresh-cell path).
///
/// # Safety
///
/// `old` is a valid Str block.
#[inline(always)]
unsafe fn takes(old: *const u8, need: u32) -> Option<u32> {
    // SAFETY: every alloc site writes the slot (see `STR_PAD_OFF`)
    let slot = unsafe { (old.add(STR_PAD_OFF) as *const u32).read() };
    pool_class_of(need)
        .is_some_and(|c| slot == class_tag(c))
        .then_some(slot)
}

/// Write `side` followed by the literal over `old` when [`takes`] says
/// it may and the side is at most [`LAND_MAX`] bytes of the literal's
/// width. Answers whether it did; on `false` nothing was touched.
///
/// # Safety
///
/// `old` is a valid Str block that is not `side`'s cell; `side` is
/// readable as [`crate::lit_meta::land_short`] asks.
#[inline(always)]
unsafe fn overwrite_lit(old: *mut u8, side: Side, bits: u64, meta: u64) -> bool {
    let header = unsafe { &*(old as *const HeapHeader) };
    let lit = lit_flags(meta);
    if ((header.flags ^ side.flags) | (side.flags ^ lit)) & STR_FLAG_IS_LATIN1 != 0
        || side.len as usize > LAND_MAX
    {
        return false;
    }
    let shift = u32::from(!side.is_latin1());
    let n = lit_len(meta);
    let (side_bytes, lit_bytes) = (side.len << shift, n << shift);
    if side_bytes as usize > LAND_MAX {
        return false;
    }
    let Some(tag) = (unsafe { takes(old, side_bytes + lit_bytes) }) else {
        return false;
    };
    unsafe {
        land_short(
            old.add(STR_DATA_OFF),
            side.ptr,
            side_bytes as usize,
            bits,
            lit_bytes as usize,
            false,
        );
        rehead(old, side.flags & lit, side.len + n, tag);
    }
    true
}

/// Write `a` followed by `b` over `old` when [`takes`] says it may and
/// each side is at most [`LAND_MAX`] bytes of one width. Both copies
/// reach back as [`crate::lit_meta::land_short`]'s does: `b`'s first,
/// then `a`'s, which ends where `b` starts and so writes over only the
/// bytes of `b`'s copy that lie before it.
///
/// # Safety
///
/// `old` is a valid Str block that is neither `a`'s nor `b`'s cell;
/// each side points `STR_DATA_OFF` or more into a live Str-layout cell.
#[inline(always)]
unsafe fn overwrite_join(old: *mut u8, a: Side, b: Side) -> bool {
    let header = unsafe { &*(old as *const HeapHeader) };
    if ((header.flags ^ a.flags) | (a.flags ^ b.flags)) & STR_FLAG_IS_LATIN1 != 0
        || a.len.max(b.len) as usize > LAND_MAX
    {
        return false;
    }
    let shift = u32::from(!a.is_latin1());
    let (a_bytes, b_bytes) = ((a.len << shift) as usize, (b.len << shift) as usize);
    if a_bytes.max(b_bytes) > LAND_MAX {
        return false;
    }
    let Some(tag) = (unsafe { takes(old, (a_bytes + b_bytes) as u32) }) else {
        return false;
    };
    unsafe {
        let dst = old.add(STR_DATA_OFF);
        let b_word = (b.ptr.add(b_bytes).sub(16) as *const u128).read_unaligned();
        let a_word = (a.ptr.add(a_bytes).sub(16) as *const u128).read_unaligned();
        (dst.add(a_bytes + b_bytes).sub(16) as *mut u128).write_unaligned(b_word);
        (dst.add(a_bytes).sub(16) as *mut u128).write_unaligned(a_word);
        rehead(old, a.flags & b.flags, a.len + b.len, tag);
    }
    true
}

/// Rewrite the whole header of a cell [`overwrite_lit`] or
/// [`overwrite_join`] wrote over — their copies reach into it: refcount
/// one, the width and ASCII marks both sides agree on (`marks`), the
/// new length, and the capacity slot `tag` [`takes`] read before the
/// copies.
///
/// # Safety
///
/// `p` is a pooled Str block exclusively ours.
#[inline(always)]
unsafe fn rehead(p: *mut u8, marks: u16, length: u32, tag: u32) {
    let flags = marks & (STR_FLAG_IS_LATIN1 | STR_FLAG_IS_ASCII);
    unsafe {
        (p as *mut u64).write(packed_header_init(false) | (flags as u64) << 48);
        (p.add(STR_LEN_OFF) as *mut u64).write(length as u64 | (tag as u64) << 32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{__torajs_str_free, StrBlock};
    use crate::concat_lit::test_support::{latin1, lit1, read, utf16};
    use crate::pool::occupancy;
    use alloc::vec;
    use alloc::vec::Vec;
    use torajs_rc::FLAG_STATIC_LITERAL;

    fn rc(p: *const u8) -> u32 {
        unsafe { (*(p as *const HeapHeader)).refcount }
    }

    fn over_lit(slots: &mut [*mut u8], i: usize, guard: u64, a: *mut u8, lit: &[u8]) -> *mut u8 {
        let (bits, meta) = lit1(lit);
        let base = slots.as_mut_ptr() as *mut u8;
        unsafe { __torajs_str_concat_lit_over(base, i as u64, guard, a, bits, meta) }
    }

    fn over(slots: &mut [*mut u8], i: usize, guard: u64, a: *mut u8, b: *mut u8) -> *mut u8 {
        let base = slots.as_mut_ptr() as *mut u8;
        unsafe { __torajs_str_concat_over(base, i as u64, guard, a, b) }
    }

    #[test]
    fn a_sole_old_cell_of_the_same_class_takes_the_result() {
        let a = latin1(b"ab");
        let old = latin1(b"zzz");
        let mut slots = [ptr::null_mut(), old];
        let pooled = occupancy();
        let r = over_lit(&mut slots, 1, 0, a, b"x");
        assert_eq!(r, old);
        assert_eq!(slots[1], old);
        assert_eq!(read(r), (b"abx".to_vec(), true, 3));
        assert_eq!(rc(r), 1);
        assert_eq!(
            occupancy(),
            pooled,
            "nothing taken from or given to the pool"
        );
        let b = latin1(b"cd");
        let r = over(&mut slots, 1, 0, a, b);
        assert_eq!(r, old);
        assert_eq!(read(r), (b"abcd".to_vec(), true, 4));
        for p in [a, b, old] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn a_shared_old_cell_keeps_its_text_and_loses_the_slot_reference() {
        let a = latin1(b"ab");
        let old = latin1(b"zzz");
        unsafe { (*(old as *mut HeapHeader)).refcount = 2 };
        let mut slots = [old];
        let r = over_lit(&mut slots, 0, 0, a, b"x");
        assert_ne!(r, old);
        assert_eq!(slots[0], r);
        assert_eq!(read(r), (b"abx".to_vec(), true, 3));
        assert_eq!(rc(r), 1);
        assert_eq!(read(old).0, b"zzz");
        assert_eq!(rc(old), 1, "the slot's reference went with the store");
        for p in [a, old, r] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn a_result_of_another_class_or_width_takes_a_fresh_cell() {
        let long = latin1(&[b'q'; 20]);
        let a = latin1(b"ab");
        let old = latin1(b"zzz");
        let mut slots = [old];
        let r = over_lit(&mut slots, 0, 0, long, b"x");
        assert_ne!(r, old, "21 bytes are the next class");
        assert_eq!(slots[0], r);
        assert_eq!(read(r).2, 21);
        let wide = utf16(&[0x4E2D]);
        slots[0] = wide;
        let r2 = over_lit(&mut slots, 0, 0, a, b"x");
        assert_ne!(r2, wide, "a UTF-16 cell does not take a Latin-1 result");
        assert_eq!(slots[0], r2);
        assert_eq!(read(r2), (b"abx".to_vec(), true, 3));
        for p in [long, a, r, r2] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn an_old_cell_that_is_an_operand_is_not_written_over() {
        let a = latin1(b"ab");
        unsafe { (*(a as *mut HeapHeader)).refcount = 2 };
        let mut slots = [a];
        let r = over_lit(&mut slots, 0, 0, a, b"x");
        assert_ne!(r, a);
        assert_eq!(slots[0], r);
        assert_eq!((read(r).0, read(a).0), (b"abx".to_vec(), b"ab".to_vec()));
        let held = latin1(b"ab");
        let b = latin1(b"cd");
        unsafe { (*(b as *mut HeapHeader)).refcount = 2 };
        let mut slots = [b];
        let r2 = over(&mut slots, 0, 0, held, b);
        assert_ne!(r2, b);
        assert_eq!((read(r2).0, read(b).0), (b"abcd".to_vec(), b"cd".to_vec()));
        for p in [a, r, held, b, r2] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn a_sole_operand_in_its_own_slot_is_not_written_over() {
        // the slot's reference is the only one, and the operand reads it
        let a = latin1(b"ab");
        let mut slots = [a];
        let base = slots.as_mut_ptr() as *mut u8;
        let (bits, meta) = lit1(b"x");
        let r = unsafe { __torajs_str_concat_lit_over(base, 0, 0, a, bits, meta) };
        assert_ne!(r, a);
        assert_eq!(slots[0], r);
        assert_eq!((read(r).0, rc(r)), (b"abx".to_vec(), 1));
        unsafe { __torajs_str_free(r) };
    }

    #[test]
    fn a_guarded_store_is_left_to_the_caller() {
        let a = latin1(b"ab");
        let old = latin1(b"zzz");
        let mut slots = [old];
        let r = over_lit(&mut slots, 0, 1 << 62, a, b"x");
        assert_ne!(r, old);
        assert_eq!(slots[0], old, "the slot is untouched");
        assert_eq!((read(old).0, rc(old)), (b"zzz".to_vec(), 1));
        assert_eq!((read(r).0, rc(r)), (b"abx".to_vec(), 1));
        let b = latin1(b"cd");
        let r2 = over(&mut slots, 0, 1, a, b);
        assert_eq!(slots[0], old);
        assert_eq!((read(r2).0, rc(r2)), (b"abcd".to_vec(), 1));
        for p in [a, b, old, r, r2] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn a_null_or_static_old_value_takes_a_fresh_cell() {
        let a = latin1(b"ab");
        let mut slots = [ptr::null_mut()];
        let r = over_lit(&mut slots, 0, 0, a, b"x");
        assert_eq!(slots[0], r);
        assert_eq!(read(r).0, b"abx");
        let stat = latin1(b"zz");
        unsafe { (*(stat as *mut HeapHeader)).flags |= FLAG_STATIC_LITERAL };
        let mut slots = [stat];
        let r2 = over_lit(&mut slots, 0, 0, a, b"x");
        assert_ne!(r2, stat);
        assert_eq!(slots[0], r2);
        assert_eq!(read(stat).0, b"zz", "a static cell is never written");
        unsafe { (*(stat as *mut HeapHeader)).flags &= !FLAG_STATIC_LITERAL };
        for p in [a, r, r2, stat] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn a_cell_with_a_recorded_capacity_takes_a_fresh_cell() {
        let a = latin1(b"kk");
        let old = StrBlock::alloc_with_capacity(0, true, 16).into_raw();
        let mut slots = [old];
        let r = over_lit(&mut slots, 0, 0, a, b"xy");
        assert_ne!(r, old);
        assert_eq!(slots[0], r);
        let flags = unsafe { (*(r as *const HeapHeader)).flags };
        assert_eq!(flags & STR_FLAG_HAS_CAPACITY, 0);
        assert_eq!(read(r), (b"kkxy".to_vec(), true, 4));
        let long = latin1(&[b'k'; 20]);
        let old2 = latin1(&[b'z'; 20]);
        let mut slots = [old2];
        let r2 = over_lit(&mut slots, 0, 0, long, b"x");
        assert_ne!(r2, old2, "a side past 16 bytes takes the fresh path");
        let mut want = vec![b'k'; 20];
        want.push(b'x');
        assert_eq!(read(r2), (want, true, 21));
        for p in [a, r, long, r2] {
            unsafe { __torajs_str_free(p) };
        }
    }

    #[test]
    fn every_pair_of_short_sides_lands_over_an_old_cell() {
        let text: Vec<u8> = (0..16u8).map(|i| b'a' + i).collect();
        let more: Vec<u8> = (0..16u8).map(|i| b'A' + i).collect();
        for na in 0..=16 {
            for nb in 0..=16 {
                let need = na + nb;
                if need == 0 {
                    continue;
                }
                let class = crate::layout::pool_class_of(need as u32).unwrap();
                let full = crate::layout::STR_POOL_PAYLOADS[class] as usize;
                let a = latin1(&text[..na]);
                let b = latin1(&more[..nb]);
                let old = latin1(&vec![0xEE; full]);
                let mut slots = [old];
                let r = over(&mut slots, 0, 0, a, b);
                assert_eq!(r, old, "na = {na}, nb = {nb}");
                let mut want = text[..na].to_vec();
                want.extend_from_slice(&more[..nb]);
                assert_eq!(read(r), (want, true, need as u32), "na = {na}, nb = {nb}");
                let rest =
                    unsafe { core::slice::from_raw_parts(r.add(STR_DATA_OFF + need), full - need) };
                assert!(rest.iter().all(|x| *x == 0xEE), "na = {na}, nb = {nb}");
                for p in [a, b, old] {
                    unsafe { __torajs_str_free(p) };
                }
            }
        }
    }

    #[test]
    fn every_short_side_lands_over_an_old_cell() {
        let text: Vec<u8> = (0..16u8).map(|i| b'a' + i).collect();
        let lits = b"12345678";
        for n in 0..=15 {
            for k in 1..=(16 - n).min(8) {
                let a = latin1(&text[..n]);
                let old = latin1(&[0xEE; 16]);
                let mut slots = [old];
                let r = over_lit(&mut slots, 0, 0, a, &lits[..k]);
                assert_eq!(r, old, "n = {n}, k = {k}");
                let mut want = text[..n].to_vec();
                want.extend_from_slice(&lits[..k]);
                assert_eq!(read(r), (want, true, (n + k) as u32), "n = {n}, k = {k}");
                let rest =
                    unsafe { core::slice::from_raw_parts(r.add(STR_DATA_OFF + n + k), 16 - n - k) };
                assert!(rest.iter().all(|b| *b == 0xEE), "n = {n}, k = {k}");
                assert_eq!(rc(r), 1);
                for p in [a, old] {
                    unsafe { __torajs_str_free(p) };
                }
            }
        }
    }
}

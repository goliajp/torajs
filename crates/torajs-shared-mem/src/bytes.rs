//! A view of shared bytes that can only be read and written one
//! access at a time. It hands out no pointer and no slice: every byte
//! goes through the primitives of `arch_aarch64`.

use core::marker::PhantomData;
use core::ptr::NonNull;

use crate::arch_aarch64::{Dir, copy_shared_units, copy_units, copy_words, w1, w2, w4, w8};
use crate::byteorder::{ByteOrder, assemble, split};
use crate::width::Width;

/// `len` shared bytes starting at `base`.
#[derive(Clone, Copy, Debug)]
pub struct SharedBytes<'a> {
    base: NonNull<u8>,
    len: usize,
    _block: PhantomData<&'a ()>,
}

// SAFETY: the bytes are made for access from any thread, and every
// access is a single instruction whose effect the processor defines
unsafe impl Send for SharedBytes<'_> {}
unsafe impl Sync for SharedBytes<'_> {}

impl<'a> SharedBytes<'a> {
    /// # Safety
    ///
    /// `base..base + len` stays mapped and readable and writable for
    /// `'a`, and is touched by other code only through this crate.
    // the shared block is the only non-test caller, and it exists on
    // macOS only
    #[cfg(any(test, target_os = "macos"))]
    #[inline]
    pub(crate) unsafe fn from_raw_parts(base: NonNull<u8>, len: usize) -> Self {
        SharedBytes {
            base,
            len,
            _block: PhantomData,
        }
    }

    /// The number of bytes.
    #[inline]
    pub fn len(self) -> usize {
        self.len
    }

    /// Whether there are no bytes.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The address of byte `off`, for this crate's own primitives.
    #[inline]
    pub(crate) fn at(self, off: usize) -> *mut u8 {
        debug_assert!(off <= self.len);
        self.base.as_ptr().wrapping_add(off)
    }

    /// The `w`-byte element at `off`, zero-extended; an unordered read
    /// that never tears.
    ///
    /// # Safety
    ///
    /// `off + w <= len` and `off` is a multiple of `w`.
    #[inline]
    pub unsafe fn load(self, off: usize, w: Width) -> u64 {
        debug_assert!(off + w.bytes() <= self.len && off.is_multiple_of(w.bytes()));
        let p = self.at(off);
        unsafe {
            match w {
                Width::W1 => w1::load(p),
                Width::W2 => w2::load(p),
                Width::W4 => w4::load(p),
                Width::W8 => w8::load(p),
            }
        }
    }

    /// Writes the low `w` bytes of `bits` at `off`; an unordered write
    /// that never tears.
    ///
    /// # Safety
    ///
    /// As [`SharedBytes::load`].
    #[inline]
    pub unsafe fn store(self, off: usize, w: Width, bits: u64) {
        debug_assert!(off + w.bytes() <= self.len && off.is_multiple_of(w.bytes()));
        let p = self.at(off);
        unsafe {
            match w {
                Width::W1 => w1::store(p, bits),
                Width::W2 => w2::store(p, bits),
                Width::W4 => w4::store(p, bits),
                Width::W8 => w8::store(p, bits),
            }
        }
    }

    /// The `w` bytes at `off` read in `order`, one byte at a time; a
    /// DataView read, which may tear.
    ///
    /// # Safety
    ///
    /// `off + w <= len`.
    #[inline]
    pub unsafe fn load_unaligned(self, off: usize, w: Width, order: ByteOrder) -> u64 {
        debug_assert!(off + w.bytes() <= self.len);
        let mut bytes = [0u8; 8];
        for (i, b) in bytes.iter_mut().take(w.bytes()).enumerate() {
            *b = unsafe { w1::load(self.at(off + i)) } as u8;
        }
        assemble(bytes, w, order)
    }

    /// Writes `bits` as `w` bytes in `order` at `off`, one byte at a
    /// time; a DataView write, which may tear.
    ///
    /// # Safety
    ///
    /// `off + w <= len`.
    #[inline]
    pub unsafe fn store_unaligned(self, off: usize, w: Width, order: ByteOrder, bits: u64) {
        debug_assert!(off + w.bytes() <= self.len);
        let bytes = split(bits, w, order);
        for (i, &b) in bytes.iter().take(w.bytes()).enumerate() {
            unsafe { w1::store(self.at(off + i), b as u64) };
        }
    }

    /// Copies `dst.len()` bytes starting at `off` into `dst`, without
    /// tearing any element of width `elem`.
    ///
    /// # Safety
    ///
    /// `off + dst.len() <= len`; `off` and `dst.len()` are multiples of
    /// `elem`.
    #[inline]
    pub unsafe fn copy_out(self, off: usize, dst: &mut [u8], elem: Width) {
        unsafe { self.copy(off, dst.as_mut_ptr(), dst.len(), elem, Dir::Out) }
    }

    /// Copies `src` into the bytes starting at `off`, without tearing
    /// any element of width `elem`.
    ///
    /// # Safety
    ///
    /// As [`SharedBytes::copy_out`] with `src.len()`.
    #[inline]
    pub unsafe fn copy_in(self, off: usize, src: &[u8], elem: Width) {
        unsafe { self.copy(off, src.as_ptr() as *mut u8, src.len(), elem, Dir::In) }
    }

    unsafe fn copy(self, off: usize, private: *mut u8, n: usize, elem: Width, dir: Dir) {
        let w = elem.bytes();
        debug_assert!(off + n <= self.len && off.is_multiple_of(w) && n.is_multiple_of(w));
        let shared = self.at(off);
        match elem {
            // a byte element never tears, and an 8-byte element is
            // 8-aligned, so 8-byte units cover both once the shared side
            // is aligned
            Width::W1 | Width::W8 => {
                let head = ((8 - (shared as usize & 7)) & 7).min(n);
                let words = (n - head) / 8;
                let tail = n - head - words * 8;
                unsafe {
                    copy_units(shared, private, head, Width::W1, dir);
                    let (s, p) = (shared.add(head), private.add(head));
                    copy_words(s, p, words, dir);
                    let (s, p) = (s.add(words * 8), p.add(words * 8));
                    copy_units(s, p, tail, Width::W1, dir);
                }
            }
            Width::W2 | Width::W4 => unsafe { copy_units(shared, private, n / w, elem, dir) },
        }
    }
}

/// Copies `n` bytes from `src` at `src_off` to `dst` at `dst_off`,
/// without tearing any element of width `elem`. The two ranges may be
/// the same block and may overlap; the result is that of reading the
/// whole source before writing, as `copyWithin` and a same-type `set`
/// require.
///
/// # Safety
///
/// `src_off + n <= src.len()` and `dst_off + n <= dst.len()`;
/// `src_off`, `dst_off` and `n` are multiples of `elem`.
pub unsafe fn copy_shared(
    src: SharedBytes<'_>,
    src_off: usize,
    dst: SharedBytes<'_>,
    dst_off: usize,
    n: usize,
    elem: Width,
) {
    let w = elem.bytes();
    debug_assert!(src_off + n <= src.len && dst_off + n <= dst.len);
    debug_assert!(src_off.is_multiple_of(w) && dst_off.is_multiple_of(w) && n.is_multiple_of(w));
    let (s, d) = (src.at(src_off), dst.at(dst_off));
    if n == 0 || s == d {
        return;
    }
    // a destination starting inside the source is written from the top
    // down, so no source byte is overwritten before it is read
    let back = (s as usize) < (d as usize) && (d as usize) < (s as usize) + n;
    unsafe {
        match elem {
            // with both sides congruent mod 8 the distance is a whole
            // number of words, so a word never reads bytes this copy has
            // already written
            Width::W1 if (s as usize ^ d as usize) & 7 == 0 => {
                let head = ((8 - (s as usize & 7)) & 7).min(n);
                let words = (n - head) / 8;
                let tail = n - head - words * 8;
                let mid = head + words * 8;
                let segs = [
                    (0, head, Width::W1),
                    (head, words, Width::W8),
                    (mid, tail, Width::W1),
                ];
                let mut run = |(at, k, u): (usize, usize, Width)| {
                    copy_shared_units(s.add(at), d.add(at), k, u, back)
                };
                if back {
                    segs.into_iter().rev().for_each(&mut run);
                } else {
                    segs.into_iter().for_each(&mut run);
                }
            }
            _ => copy_shared_units(s, d, n / w, elem, back),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[repr(align(64))]
    struct Area([u8; 4097 + 64]);

    fn fresh() -> Area {
        let mut a = Area([0; 4097 + 64]);
        for (i, b) in a.0.iter_mut().enumerate() {
            *b = (i * 31 + 5) as u8;
        }
        a
    }

    fn view(a: &mut Area) -> SharedBytes<'_> {
        let len = a.0.len();
        unsafe { SharedBytes::from_raw_parts(NonNull::new(a.0.as_mut_ptr()).unwrap(), len) }
    }

    #[test]
    fn aligned_round_trip_at_each_width() {
        let mut a = fresh();
        let b = view(&mut a);
        for w in [Width::W1, Width::W2, Width::W4, Width::W8] {
            let off = 16 + w.bytes();
            unsafe { b.store(off, w, 0xA1B2_C3D4_E5F6_0718) };
            assert_eq!(unsafe { b.load(off, w) }, 0xA1B2_C3D4_E5F6_0718 & w.mask());
        }
    }

    #[test]
    fn unaligned_accesses_follow_byteorder() {
        for w in [Width::W2, Width::W4, Width::W8] {
            for order in [ByteOrder::Little, ByteOrder::Big] {
                let mut a = fresh();
                let b = view(&mut a);
                let v = 0x0102_0304_0506_0708 & w.mask();
                unsafe { b.store_unaligned(3, w, order, v) };
                let expect = split(v, w, order);
                assert_eq!(a.0[3..3 + w.bytes()], expect[..w.bytes()]);
                let b = view(&mut a);
                assert_eq!(unsafe { b.load_unaligned(3, w, order) }, v);
                let f = fresh();
                assert_eq!(a.0[..3], f.0[..3]);
                assert_eq!(a.0[3 + w.bytes()..], f.0[3 + w.bytes()..]);
            }
        }
    }

    #[test]
    fn copies_match_a_bytewise_copy() {
        for elem in [Width::W1, Width::W2, Width::W4, Width::W8] {
            let w = elem.bytes();
            for len in [0usize, 1, 7, 8, 9, 4097] {
                let len = len / w * w;
                for start in 0..8usize {
                    if !start.is_multiple_of(w) {
                        continue;
                    }
                    let mut a = fresh();
                    let reference = fresh();
                    let mut out: Vec<u8> = std::vec![0xCC; len];
                    unsafe { view(&mut a).copy_out(start, &mut out, elem) };
                    assert_eq!(out[..], reference.0[start..start + len]);

                    let src: Vec<u8> = (0..len).map(|i| (i * 3 + 1) as u8).collect();
                    unsafe { view(&mut a).copy_in(start, &src, elem) };
                    assert_eq!(a.0[start..start + len], src[..]);
                    assert_eq!(a.0[..start], reference.0[..start]);
                    assert_eq!(a.0[start + len..], reference.0[start + len..]);
                }
            }
        }
    }

    /// `Int32Array` 1..8 on one shared block, as `ta.copyWithin(t, s, e)`
    /// with non-negative indices already resolved.
    fn i32_copy_within(t: usize, s: usize, e: usize) -> [i32; 8] {
        let mut a = Area([0; 4097 + 64]);
        for i in 0..8 {
            a.0[i * 4..i * 4 + 4].copy_from_slice(&(i as i32 + 1).to_le_bytes());
        }
        let b = view(&mut a);
        unsafe { copy_shared(b, s * 4, b, t * 4, (e - s) * 4, Width::W4) };
        core::array::from_fn(|i| i32::from_le_bytes(a.0[i * 4..i * 4 + 4].try_into().unwrap()))
    }

    fn u8_copy_within(t: usize, s: usize, e: usize) -> [u8; 16] {
        let mut a = Area([0; 4097 + 64]);
        for i in 0..16 {
            a.0[i] = i as u8;
        }
        let b = view(&mut a);
        unsafe { copy_shared(b, s, b, t, e - s, Width::W1) };
        a.0[..16].try_into().unwrap()
    }

    // expected values are what bun prints for the same calls on a
    // SharedArrayBuffer
    #[test]
    fn copy_within_matches_bun() {
        assert_eq!(i32_copy_within(2, 0, 5), [1, 2, 1, 2, 3, 4, 5, 8]);
        assert_eq!(i32_copy_within(0, 2, 7), [3, 4, 5, 6, 7, 6, 7, 8]);
        assert_eq!(i32_copy_within(1, 0, 7), [1, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(i32_copy_within(0, 1, 8), [2, 3, 4, 5, 6, 7, 8, 8]);
        // copyWithin(-3, 0, 2)
        assert_eq!(i32_copy_within(5, 0, 2), [1, 2, 3, 4, 5, 1, 2, 8]);
        assert_eq!(i32_copy_within(3, 3, 8), [1, 2, 3, 4, 5, 6, 7, 8]);
        // set(subarray(0, 5), 2) and set(subarray(2, 7), 0) print the same
        // as the first two
        assert_eq!(
            u8_copy_within(3, 0, 10),
            [0, 1, 2, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 13, 14, 15]
        );
        assert_eq!(
            u8_copy_within(0, 3, 13),
            [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 10, 11, 12, 13, 14, 15]
        );
    }

    #[repr(align(64))]
    struct Wide([u8; 4097 + 128]);

    #[test]
    fn overlapping_copies_match_ptr_copy() {
        for elem in [Width::W1, Width::W2, Width::W4, Width::W8] {
            let w = elem.bytes();
            for len in [0usize, 1, 7, 8, 9, 4097] {
                let len = len / w * w;
                for start in (0..8usize).filter(|s| s.is_multiple_of(w)) {
                    for delta in [-16isize, -8, -4, -2, -1, 1, 2, 4, 8, 16] {
                        if delta.unsigned_abs() % w != 0 {
                            continue;
                        }
                        let mut a = Wide([0; 4097 + 128]);
                        for (i, b) in a.0.iter_mut().enumerate() {
                            *b = (i * 31 + 5) as u8;
                        }
                        let mut expect = a.0;
                        let s = 32 + start;
                        let d = s.wrapping_add_signed(delta);
                        unsafe {
                            core::ptr::copy(expect.as_ptr().add(s), expect.as_mut_ptr().add(d), len)
                        };
                        let n = a.0.len();
                        let b = unsafe {
                            SharedBytes::from_raw_parts(NonNull::new(a.0.as_mut_ptr()).unwrap(), n)
                        };
                        unsafe { copy_shared(b, s, b, d, len, elem) };
                        assert!(
                            a.0 == expect,
                            "{elem:?} len {len} start {start} delta {delta}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn copies_between_two_blocks() {
        // 3 to 11 is not congruent mod 8, 3 to 19 is
        for at in [11usize, 19] {
            let mut x = fresh();
            let mut y = Area([0xCC; 4097 + 64]);
            let (bx, by) = (view(&mut x), view(&mut y));
            unsafe { copy_shared(bx, 3, by, at, 4000, Width::W1) };
            let f = fresh();
            assert_eq!(y.0[at..at + 4000], f.0[3..4003]);
            assert!(
                y.0[..at]
                    .iter()
                    .chain(&y.0[at + 4000..])
                    .all(|&b| b == 0xCC)
            );
        }
    }
}

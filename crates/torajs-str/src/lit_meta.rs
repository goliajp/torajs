//! How a short literal travels by value: `bits` holds its payload
//! bytes, `meta` its header flag bits and code-unit count (see
//! [`crate::concat_lit`]), and the stores that land it in a cell.

pub use torajs_abi::str::{LIT_META_LEN_MASK, LIT_META_LEN_SHIFT};

// `bits` is written with plain integer stores
const _: () = assert!(cfg!(target_endian = "little"));

#[inline(always)]
pub(crate) fn lit_len(meta: u64) -> u32 {
    (meta >> LIT_META_LEN_SHIFT) as u32 & LIT_META_LEN_MASK
}

/// The literal's flag bits; the length bits ride along, and every
/// reader masks with the flag it asks about.
#[inline(always)]
pub(crate) fn lit_flags(meta: u64) -> u16 {
    meta as u16
}

/// Store the low `n` bytes of `bits` at `dst`, `1 <= n <= 8`.
///
/// # Safety
///
/// `dst` is writable for `n` bytes.
#[inline(always)]
pub(crate) unsafe fn write_low_bytes(dst: *mut u8, bits: u64, n: usize) {
    unsafe {
        if n == 1 {
            dst.write(bits as u8);
        } else if n == 8 {
            (dst as *mut u64).write_unaligned(bits);
        } else if n >= 4 {
            // two overlapping 4-byte stores cover 4..=7
            (dst as *mut u32).write_unaligned(bits as u32);
            (dst.add(n - 4) as *mut u32).write_unaligned((bits >> ((n - 4) * 8)) as u32);
        } else {
            (dst as *mut u16).write_unaligned(bits as u16);
            (dst.add(n - 2) as *mut u16).write_unaligned((bits >> ((n - 2) * 8)) as u16);
        }
    }
}

/// Longest side [`land_short`] takes, in bytes.
pub(crate) const LAND_MAX: usize = 16;

/// Write a side of `n <= LAND_MAX` bytes at `src` and a literal of
/// `lit` bytes held in `bits` into a fresh cell's payload at `dst`, the
/// literal first when `lit_first`, with one 16-byte copy and one 8-byte
/// store ending where each piece ends.
///
/// Both reach back before the piece they land: the copy reads the 16
/// bytes that end at `src + n` and writes them to end at the piece's
/// end, the store writes the literal into the top bytes of a word. A
/// Str payload is always preceded by its own 16-byte header, so the
/// read stays inside the side's cell (a view's or part's parent cell):
/// it never touches a byte past the cell's payload, but it does read
/// the header, refcount word included — harmless while one thread owns
/// the cell, a racing read once cells are shared across threads. The
/// stores land in the cell's header and payload; the caller writes the
/// header afterwards. Order matters: the literal's word overlaps the
/// side when the literal comes last, and the side's copy overlaps the
/// literal when it comes first, so the later store is the one whose
/// bytes are kept.
///
/// # Safety
///
/// `src` points `STR_DATA_OFF` or more into a live Str-layout cell and
/// is readable for `n` bytes; `dst` is the payload of a block whose
/// header the caller rewrites afterwards and which holds `n + lit`
/// payload bytes; `1 <= lit <= 8`.
#[inline(always)]
pub(crate) unsafe fn land_short(
    dst: *mut u8,
    src: *const u8,
    n: usize,
    bits: u64,
    lit: usize,
    lit_first: bool,
) {
    unsafe {
        let side = (src.add(n).sub(16) as *const u128).read_unaligned();
        let word = bits << (64 - 8 * lit as u32);
        if lit_first {
            (dst.add(lit + n).sub(16) as *mut u128).write_unaligned(side);
            (dst.add(lit).sub(8) as *mut u64).write_unaligned(word);
        } else {
            (dst.add(n + lit).sub(8) as *mut u64).write_unaligned(word);
            (dst.add(n).sub(16) as *mut u128).write_unaligned(side);
        }
    }
}

/// Store `n` Latin-1 code units held in `bits` at `dst` as UTF-16 LE.
///
/// # Safety
///
/// `dst` is writable for `2 * n` bytes.
#[inline(always)]
pub(crate) unsafe fn write_widened(dst: *mut u8, bits: u64, n: usize) {
    for i in 0..n {
        let unit = (bits >> (i * 8)) as u8 as u16;
        unsafe { (dst.add(i * 2) as *mut u16).write_unaligned(unit) };
    }
}

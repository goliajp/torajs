//! Strs from the bytes the OS hands a process: argv entries, the cwd,
//! env values. They are UTF-8 by convention and decoded as such, with
//! the lossy rule Node and bun apply to them.

use core::ffi::c_char;

use super::{__torajs_str_alloc_pooled, __torajs_str_alloc_pooled_enc, STR_HDR_SIZE};
use torajs_mem::strlen;

/// A Str from bytes the OS hands over (an argv entry, the cwd, an env
/// value). They are UTF-8 by convention: an all-ASCII payload is
/// copied byte for byte; anything above ASCII is decoded, so `"é"` is
/// one code unit, not the two-unit `"Ã©"`. Called once per string a
/// program asks the OS for, so it is one out-of-line copy compiled for
/// size rather than a scan inlined into every caller. The `os` and
/// `child_process` runtimes call this same copy, which every program
/// links with the argv entry.
///
/// # Safety
/// The string runtime must be usable.
#[inline(never)]
#[optimize(size)]
pub unsafe fn alloc_str(payload: &[u8]) -> *mut u8 {
    if payload.iter().any(|b| *b >= 0x80) {
        return unsafe { alloc_str_utf8(payload) };
    }
    let s = unsafe { __torajs_str_alloc_pooled(payload.len() as u64) };
    if !payload.is_empty() {
        unsafe {
            core::ptr::copy_nonoverlapping(payload.as_ptr(), s.add(STR_HDR_SIZE), payload.len())
        };
    }
    s
}

/// The non-ASCII half of [`alloc_str`]. Bytes that are not UTF-8
/// become U+FFFD, one per maximal ill-formed subsequence (the WHATWG
/// decoder's rule, which Node and bun apply to argv and env). One walk
/// sizes the Str and picks Latin-1 or UTF-16, a second fills it. The
/// decoder is local rather than the string runtime's WTF-8 re-encoder,
/// which every program reading argv would otherwise link.
#[cold]
#[inline(never)]
#[optimize(size)]
unsafe fn alloc_str_utf8(payload: &[u8]) -> *mut u8 {
    let (mut units, mut max_cp, mut at) = (0u64, 0u32, 0usize);
    while let Some(cp) = next_lossy(payload, &mut at) {
        max_cp = max_cp.max(cp);
        units += 1 + (cp > 0xFFFF) as u64;
    }
    let latin1 = max_cp <= 0xFF;
    let s = unsafe { __torajs_str_alloc_pooled_enc(units, latin1 as i64) };
    let mut dst = unsafe { s.add(STR_HDR_SIZE) };
    at = 0;
    while let Some(cp) = next_lossy(payload, &mut at) {
        if latin1 {
            unsafe { dst.write(cp as u8) };
            dst = unsafe { dst.add(1) };
            continue;
        }
        let mut unit = cp;
        // a supplementary-plane code point is a surrogate pair
        if let Some(off) = cp.checked_sub(0x10000) {
            dst = unsafe { put_utf16(dst, 0xD800 | (off >> 10)) };
            unit = 0xDC00 | (off & 0x3FF);
        }
        dst = unsafe { put_utf16(dst, unit) };
    }
    s
}

/// Store one UTF-16 LE code unit at `dst`; the address after it.
#[inline(always)]
unsafe fn put_utf16(dst: *mut u8, unit: u32) -> *mut u8 {
    let bytes = (unit as u16).to_le_bytes();
    unsafe { dst.cast::<[u8; 2]>().write_unaligned(bytes) };
    unsafe { dst.add(2) }
}

#[inline]
pub(crate) unsafe fn alloc_str_from_cstr(c: *const c_char) -> *mut u8 {
    let len = unsafe { strlen(c) };
    unsafe { alloc_str(core::slice::from_raw_parts(c.cast::<u8>(), len)) }
}

/// Decode the code point at `bytes[*at..]` and step `*at` past it, or
/// `None` at the end. Every maximal subpart of an ill-formed sequence
/// is one U+FFFD (the WHATWG decoder's rule, also
/// `String::from_utf8_lossy`'s): a lead byte that can start no
/// sequence, a sequence cut short by a byte outside the range its
/// position allows, or one cut short by the end. Overlong forms,
/// surrogates and code points past U+10FFFF are refused at the second
/// byte, so each value is a Unicode scalar value. Out of line and
/// compiled for size: a caller walks its input twice (measure, then
/// fill) through this one copy.
#[inline(never)]
#[optimize(size)]
fn next_lossy(bytes: &[u8], at: &mut usize) -> Option<u32> {
    let b0 = *bytes.get(*at)?;
    *at += 1;
    // continuation bytes still needed, the value so far, and the range
    // the second byte must fall in
    let (mut need, mut cp, mut lo, mut hi) = match b0 {
        0x00..=0x7F => return Some(b0 as u32),
        0xC2..=0xDF => (1, (b0 & 0x1F) as u32, 0x80, 0xBF),
        0xE0 => (2, 0, 0xA0, 0xBF),
        0xED => (2, 0x0D, 0x80, 0x9F),
        0xE1..=0xEF => (2, (b0 & 0x0F) as u32, 0x80, 0xBF),
        0xF0 => (3, 0, 0x90, 0xBF),
        0xF4 => (3, 0x04, 0x80, 0x8F),
        0xF1..=0xF3 => (3, (b0 & 0x07) as u32, 0x80, 0xBF),
        _ => return Some(0xFFFD),
    };
    while need > 0 {
        match bytes.get(*at) {
            Some(&b) if (lo..=hi).contains(&b) => {
                cp = (cp << 6) | (b & 0x3F) as u32;
                *at += 1;
                need -= 1;
                (lo, hi) = (0x80, 0xBF);
            }
            _ => return Some(0xFFFD),
        }
    }
    Some(cp)
}

#[cfg(test)]
mod tests {
    use super::next_lossy;

    fn ours(bytes: &[u8]) -> Vec<u32> {
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(cp) = next_lossy(bytes, &mut at) {
            out.push(cp);
        }
        out
    }

    fn std_lossy(bytes: &[u8]) -> Vec<u32> {
        String::from_utf8_lossy(bytes)
            .chars()
            .map(|c| c as u32)
            .collect()
    }

    #[test]
    fn decodes_what_bun_prints_for_argv() {
        assert_eq!(ours("é".as_bytes()), [0xE9]);
        assert_eq!(ours("日本".as_bytes()), [0x65E5, 0x672C]);
        assert_eq!(ours("😀".as_bytes()), [0x1F600]);
        assert_eq!(ours(b"\xff\xfe"), [0xFFFD, 0xFFFD]);
        assert_eq!(ours(b"a"), [0x61]);
        assert_eq!(ours(b""), [0u32; 0]);
    }

    #[test]
    fn one_replacement_per_maximal_subpart() {
        // a truncated three-byte sequence is one subpart; the ASCII after it stands
        assert_eq!(ours(b"\xE6\x97a"), [0xFFFD, 0x61]);
        // a surrogate's second byte is out of range for ED: two subparts plus the third byte
        assert_eq!(ours(b"\xED\xA0\x80"), [0xFFFD, 0xFFFD, 0xFFFD]);
        // overlong and past-U+10FFFF lead bytes never start a sequence
        assert_eq!(ours(b"\xC0\xAF\xF5\x80"), [0xFFFD; 4]);
        // a truncated four-byte sequence at the end is one subpart
        assert_eq!(ours(b"\xF0\x9F\x98"), [0xFFFD]);
    }

    #[test]
    fn matches_std_on_every_two_byte_input() {
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                let s = [a, b];
                assert_eq!(ours(&s), std_lossy(&s), "{s:02x?}");
            }
        }
    }

    #[test]
    fn matches_std_on_generated_longer_inputs() {
        // bytes biased toward lead and continuation values, where the rules live
        const PICK: [u8; 16] = [
            0x41, 0x7F, 0x80, 0x8F, 0x90, 0x9F, 0xA0, 0xBF, 0xC2, 0xDF, 0xE0, 0xED, 0xEF, 0xF0,
            0xF4, 0xF5,
        ];
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..200_000 {
            let mut s = [0u8; 6];
            for slot in &mut s {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                *slot = PICK[(x >> 60) as usize];
            }
            let n = 1 + ((x >> 32) % 6) as usize;
            assert_eq!(ours(&s[..n]), std_lossy(&s[..n]), "{:02x?}", &s[..n]);
        }
    }
}

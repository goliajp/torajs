//! Whether an array's builtin [[Prototype]] chain can hold an index
//! property, so that a read of a hole (§10.1.8.1 OrdinaryGet: not an
//! own property, ask the prototype) may answer `undefined` without the
//! walk.
//!
//! The chain is %Array.prototype% then %Object.prototype%, whose own
//! [[Prototype]] cannot change (§10.4.7). Two facts make the answer
//! "none": %Array.prototype% has length 0, which leaves it no index
//! property (§10.4.2.1 raises the length past every index defined on
//! an array), and [`INDEX_KEY_BIT`] of the singleton touch word is
//! clear. The bit is raised, never cleared, when a key that may spell
//! an index is written on any builtin prototype singleton, or when a
//! program replaces an array's prototype. A deleted key leaves it
//! raised, which only sends readers the long way.

use core::ffi::c_void;
use core::sync::atomic::Ordering;

use super::patch_bits::TOUCHED;
use super::{ARRAY_PROTO_TAG, SLOTS};
use crate::str_wtf8::{STR_DATA_OFF, STR_FLAG_IS_LATIN1, STR_FLAGS_SUBSTR, STR_LEN_OFF};

/// Set once a builtin prototype may hold an index key, or an array left
/// the builtin chain. It shares the touch word, whose other bits are one
/// per prototype tag, so the fact costs no storage of its own. No data
/// is published with it.
pub(super) const INDEX_KEY_BIT: u64 = 1 << 63;

/// Raise the bit: an array's prototype was replaced.
#[inline]
pub fn raise_proto_index_keys() {
    TOUCHED.fetch_or(INDEX_KEY_BIT, Ordering::Relaxed);
}

/// True proves no index property on the builtin chain of an array that
/// never left it.
#[inline]
pub fn proto_index_keys_absent() -> bool {
    if TOUCHED.load(Ordering::Relaxed) & INDEX_KEY_BIT != 0 {
        return false;
    }
    let ap = SLOTS[ARRAY_PROTO_TAG].load(Ordering::Acquire);
    ap == 0 || unsafe { *((ap as *const u8).add(torajs_abi::arr::ARR_LEN_OFF) as *const u64) } == 0
}

/// [`INDEX_KEY_BIT`] when `key`, written on a singleton, may spell an
/// index ([`key_may_be_index`]), else 0.
///
/// # Safety
/// `key` is null or a live Str or Symbol cell.
pub(super) unsafe fn index_key_bit(key: *const c_void) -> u64 {
    if unsafe { key_may_be_index(key) } {
        INDEX_KEY_BIT
    } else {
        0
    }
}

/// A Str key that starts with an ASCII digit, or one whose bytes cannot
/// be read in place (a substring view, a two-byte payload): a superset
/// of the canonical index spellings. A null key (a delete) and a Symbol
/// are not.
///
/// # Safety
/// `key` is null or a live Str or Symbol cell.
unsafe fn key_may_be_index(key: *const c_void) -> bool {
    if key.is_null() {
        return false;
    }
    let k = key.cast::<u8>();
    if unsafe { k.add(4).cast::<u16>().read() } != crate::Tag::Str as u16 {
        return false;
    }
    let flags = unsafe { k.add(6).cast::<u16>().read() };
    if flags & (STR_FLAG_IS_LATIN1 | STR_FLAGS_SUBSTR) != STR_FLAG_IS_LATIN1 {
        return true;
    }
    let len = unsafe { k.add(STR_LEN_OFF).cast::<u32>().read() };
    len > 0 && unsafe { k.add(STR_DATA_OFF).read() }.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key cell: type tag, header flags and, for a Str, a length and
    /// payload at the Str offsets.
    fn cell(tag: crate::Tag, flags: u16, payload: &[u8]) -> Vec<u64> {
        let mut v = vec![0u64; (STR_DATA_OFF + payload.len()).div_ceil(8) + 1];
        let p = v.as_mut_ptr().cast::<u8>();
        unsafe {
            p.add(4).cast::<u16>().write(tag as u16);
            p.add(6).cast::<u16>().write(flags);
            p.add(STR_LEN_OFF).cast::<u32>().write(payload.len() as u32);
            core::ptr::copy_nonoverlapping(payload.as_ptr(), p.add(STR_DATA_OFF), payload.len());
        }
        v
    }

    fn may(v: &[u64]) -> bool {
        unsafe { key_may_be_index(v.as_ptr().cast()) }
    }

    #[test]
    fn digit_led_latin1_keys_may_be_an_index() {
        let latin1 = STR_FLAG_IS_LATIN1;
        assert!(may(&cell(crate::Tag::Str, latin1, b"3")));
        assert!(may(&cell(crate::Tag::Str, latin1, b"01")));
        assert!(may(&cell(crate::Tag::Str, latin1, b"4294967295")));
        assert!(!may(&cell(crate::Tag::Str, latin1, b"a1")));
        assert!(!may(&cell(crate::Tag::Str, latin1, b"-1")));
        assert!(!may(&cell(crate::Tag::Str, latin1, b"")));
    }

    #[test]
    fn unreadable_payloads_count_as_an_index() {
        // a substring view and a two-byte payload, whatever their bytes
        assert!(may(&cell(
            crate::Tag::Str,
            STR_FLAG_IS_LATIN1 | STR_FLAGS_SUBSTR,
            b"x"
        )));
        assert!(may(&cell(crate::Tag::Str, 0, b"x")));
    }

    #[test]
    fn deletes_and_symbols_are_not_an_index() {
        assert!(!unsafe { key_may_be_index(core::ptr::null()) });
        assert!(!may(&cell(crate::Tag::Symbol, STR_FLAG_IS_LATIN1, b"3")));
    }
}

//! `crypto.getRandomValues` / `crypto.randomUUID` (W3C Web Crypto
//! §10.1.1 / §10.1.2).
//!
//! The bytes come from the kernel CSPRNG through torajs-num's
//! `__torajs_entropy_fill`, which crosses by `extern "C"` like every
//! other behaviour this crate borrows.
//!
//! Web Crypto raises a `TypeMismatchError` / `QuotaExceededError`
//! DOMException for the two rejections of a view. The DOMException
//! class lives in the program (injected TypeScript), so the fill kernel
//! answers which rejection it was and the method around it throws.

use core::ffi::c_char;

use torajs_anyvalue::nanbox::{AnyValue, as_void_ptr};

use crate::dataview::is_dataview;
use crate::typedarray::{Kind, is_typedarray, kind_of, resolve, views_immutable};

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_entropy_fill(ptr: *mut u8, len: u64) -> i64;
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
}

/// The most bytes one `getRandomValues` call may fill (§10.1.1 step 2).
pub const QUOTA: i64 = 65536;

/// Whether `getRandomValues` accepts a view of this element type: the
/// integer ones (§10.1.1 step 1).
pub const fn is_integer_kind(kind: Kind) -> bool {
    !matches!(kind, Kind::Float16 | Kind::Float32 | Kind::Float64)
}

/// The version-4 UUID text of 16 random bytes (RFC 9562 §5.4):
/// version nibble 4, variant bits 10, lowercase hex, 8-4-4-4-12.
pub fn uuid_v4_text(mut bytes: [u8; 16]) -> [u8; 36] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut out = [b'-'; 36];
    let mut at = 0;
    for (i, b) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            at += 1;
        }
        out[at] = HEX[(b >> 4) as usize];
        out[at + 1] = HEX[(b & 0x0f) as usize];
        at += 2;
    }
    out
}

/// What [`__torajs_crypto_random_fill`] answers: the view was filled
/// (or left alone, or a TypeError is pending).
pub const FILLED: i64 = 0;
/// An ArrayBufferView whose element type is not an integer one: the
/// caller throws a `TypeMismatchError` DOMException.
pub const TYPE_MISMATCH: i64 = 1;
/// More than [`QUOTA`] bytes: the caller throws a `QuotaExceededError`
/// DOMException.
pub const QUOTA_EXCEEDED: i64 = 2;

/// §10.1.1 `getRandomValues(array)`: fills the view in place. The
/// method around it answers the argument itself, so the kernel answers
/// only which step rejected the view. A value that is not an
/// ArrayBufferView at all fails the WebIDL conversion of the argument
/// and is a TypeError raised here. A view whose buffer is detached has
/// no bytes and is left untouched.
///
/// # Safety
/// `view` is a live AnyValue (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_crypto_random_fill(view: AnyValue) -> i64 {
    unsafe {
        if !is_typedarray(view) {
            if is_dataview(view) {
                return TYPE_MISMATCH;
            }
            __torajs_throw_type_error(
                c"crypto.getRandomValues: the argument is not an ArrayBufferView".as_ptr(),
            );
            return FILLED;
        }
        let ptr = as_void_ptr(view);
        let kind = kind_of(ptr);
        if !is_integer_kind(kind) {
            return TYPE_MISMATCH;
        }
        // The bytes of an immutable buffer may not be modified by
        // anything an implementation does (immutable-arraybuffer
        // proposal, AllocateImmutableArrayBuffer). WebIDL has no
        // clause for it yet; TypeError is the answer its conversion
        // gives the other buffer kinds an operation does not accept
        // (shared, resizable).
        if views_immutable(ptr) {
            __torajs_throw_type_error(
                c"crypto.getRandomValues: the view's buffer is immutable".as_ptr(),
            );
            return FILLED;
        }
        if let Some((base, len)) = resolve(ptr) {
            let bytes = len * kind.element_size();
            if bytes > QUOTA {
                return QUOTA_EXCEEDED;
            }
            if __torajs_entropy_fill(base, bytes as u64) != 0 {
                __torajs_throw_type_error(
                    c"crypto.getRandomValues: the system entropy source failed".as_ptr(),
                );
            }
        }
        FILLED
    }
}

/// §10.1.2 `randomUUID()`: an owned 36-unit Str, or null with a
/// pending TypeError when the entropy source fails (the caller's throw
/// check leaves before anything reads the result).
///
/// # Safety
/// Takes no pointer arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_crypto_random_uuid() -> *mut u8 {
    let mut bytes = [0u8; 16];
    unsafe {
        if __torajs_entropy_fill(bytes.as_mut_ptr(), 16) != 0 {
            __torajs_throw_type_error(
                c"crypto.randomUUID: the system entropy source failed".as_ptr(),
            );
            return core::ptr::null_mut();
        }
        let text = uuid_v4_text(bytes);
        __torajs_str_alloc(text.as_ptr(), text.len() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_text_has_version_and_variant() {
        let t = uuid_v4_text([0xff; 16]);
        assert_eq!(&t, b"ffffffff-ffff-4fff-bfff-ffffffffffff");
        let t = uuid_v4_text([0; 16]);
        assert_eq!(&t, b"00000000-0000-4000-8000-000000000000");
    }

    #[test]
    fn uuid_text_keeps_byte_order() {
        let bytes: [u8; 16] = core::array::from_fn(|i| i as u8);
        let t = uuid_v4_text(bytes);
        assert_eq!(&t, b"00010203-0405-4607-8809-0a0b0c0d0e0f");
    }

    #[test]
    fn only_integer_kinds_are_accepted() {
        for k in [Kind::Float16, Kind::Float32, Kind::Float64] {
            assert!(!is_integer_kind(k));
        }
        for k in [
            Kind::Int8,
            Kind::Uint8,
            Kind::Uint8Clamped,
            Kind::Int16,
            Kind::Uint16,
            Kind::Int32,
            Kind::Uint32,
            Kind::BigInt64,
            Kind::BigUint64,
        ] {
            assert!(is_integer_kind(k));
        }
    }
}

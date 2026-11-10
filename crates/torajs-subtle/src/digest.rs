//! `SubtleCrypto.digest` (Web Crypto §14.3.5): the algorithm name
//! lookup and the hash of a BufferSource's bytes into a new ArrayBuffer.

use core::ffi::{c_char, c_void};

use torajs_anyvalue::nanbox::{AnyValue, VALUE_UNDEFINED};
use torajs_buffer::arraybuffer::{buffer_source, mint};
use torajs_crypto::sha2::{sha256, sha384, sha512};

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const c_char);
}

/// The answers of [`__torajs_subtle_digest_alg`]: 0 is a name the
/// registry does not hold for `digest`.
const SHA256: u8 = 1;
const SHA384: u8 = 2;
const SHA512: u8 = 3;
/// The `alg` of [`__torajs_subtle_digest`] that only copies the bytes.
const COPY: u8 = 4;

/// The algorithm a normalized name stands for. The comparison is an
/// ASCII case-insensitive match (§18.4 step 5), so `"ſha-256"` matches
/// nothing even though its Unicode uppercase is `"SHA-256"`. SHA-1 is
/// registered for `digest` but not provided here, and answers 0 too.
fn lookup(name: &[u8]) -> u8 {
    for (id, want) in [
        (SHA256, b"sha-256".as_slice()),
        (SHA384, b"sha-384"),
        (SHA512, b"sha-512"),
    ] {
        if name.eq_ignore_ascii_case(want) {
            return id;
        }
    }
    0
}

/// The algorithm id of `name` for `digest`, 0 when it names none.
///
/// # Safety
/// `name` is a live Str cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_subtle_digest_alg(name: *const c_void) -> i64 {
    i64::from(lookup(
        unsafe { torajs_rc::str_wtf8::StrWtf8::of(name) }.as_bytes(),
    ))
}

/// The digest of `data`'s bytes under algorithm `alg` (an id of
/// [`__torajs_subtle_digest_alg`]) as a new ArrayBuffer. A `data` that
/// is no BufferSource (`undefined` included: the argument is required)
/// leaves a pending TypeError, the WebIDL conversion of the argument.
/// `alg` 0 only runs that conversion and answers `undefined`; `alg` 4
/// answers a copy of the bytes (§14.3.5 step 2, taken before user code
/// can run in the algorithm's normalization).
///
/// # Safety
/// `data` is a live AnyValue (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_subtle_digest(alg: f64, data: AnyValue) -> AnyValue {
    let bytes = if data == VALUE_UNDEFINED {
        None
    } else {
        unsafe { buffer_source(data) }
    };
    let Some(bytes) = bytes else {
        unsafe {
            __torajs_throw_type_error(
                c"The data argument must be an ArrayBuffer or an ArrayBufferView".as_ptr(),
            )
        };
        return VALUE_UNDEFINED;
    };
    unsafe {
        match alg as u8 {
            SHA256 => mint(&sha256(bytes)),
            SHA384 => mint(&sha384(bytes)),
            SHA512 => mint(&sha512(bytes)),
            COPY => mint(bytes),
            _ => VALUE_UNDEFINED,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_ascii_case_insensitively() {
        assert_eq!(lookup(b"SHA-256"), SHA256);
        assert_eq!(lookup(b"sha-384"), SHA384);
        assert_eq!(lookup(b"Sha-512"), SHA512);
        assert_eq!(lookup(b"SHA-1"), 0);
        assert_eq!(lookup(b"SHA256"), 0);
        assert_eq!(lookup("ſha-256".as_bytes()), 0);
        assert_eq!(lookup(b""), 0);
    }
}

//! `SubtleCrypto.sign` / `verify` for HMAC (Web Crypto §31.6.1,
//! §31.6.2): the operation itself, once the injected class has run every
//! WebIDL conversion, the normalization and the key checks.

use torajs_anyvalue::nanbox::{AnyValue, VALUE_FALSE, VALUE_TRUE, VALUE_UNDEFINED};
use torajs_buffer::arraybuffer::{buffer_source, mint};
use torajs_crypto::Digest;
use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::hmac::Hmac;
use torajs_crypto::sha2::{Sha256, Sha384, Sha512};

/// The hash ids of `mode`, as `__torajs_subtle_digest_alg` numbers them.
const SHA256: u8 = 1;
const SHA384: u8 = 2;
const SHA512: u8 = 3;
/// The bit of `mode` that asks for a verification.
const VERIFY: u8 = 8;

/// The tag of `data` under `key`, as a new ArrayBuffer; the copy on the
/// stack is wiped.
fn sign<D: Digest>(key: &[u8], data: &[u8]) -> AnyValue {
    let mut tag = Hmac::<D>::mac(key, data);
    let v = unsafe { mint(tag.as_ref()) };
    zeroize(tag.as_mut());
    v
}

/// Whether `sig` is the tag of `data` under `key`, compared in constant
/// time; a signature of another length is not it.
fn verify<D: Digest>(key: &[u8], data: &[u8], sig: &[u8]) -> bool {
    Hmac::<D>::new(key).chain(data).verify(sig).is_ok()
}

/// HMAC over `data`'s bytes with `key`'s raw bytes. `mode` is the hash id
/// (1 SHA-256, 2 SHA-384, 3 SHA-512), plus 8 to verify `sig` instead of
/// signing. Signing answers the tag as a new ArrayBuffer (a pending
/// RangeError when it cannot be allocated); verifying answers a boolean.
/// `undefined` answers a `mode` or an argument outside this contract.
///
/// # Safety
/// `key` and `data` are live AnyValues (borrowed), each a BufferSource;
/// so is `sig` when verifying, which is `undefined` otherwise.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_subtle_hmac(
    mode: f64,
    key: AnyValue,
    data: AnyValue,
    sig: AnyValue,
) -> AnyValue {
    let mode = mode as u8;
    let (Some(key), Some(data)) = (unsafe { (buffer_source(key), buffer_source(data)) }) else {
        return VALUE_UNDEFINED;
    };
    if mode & VERIFY == 0 {
        return match mode {
            SHA256 => sign::<Sha256>(key, data),
            SHA384 => sign::<Sha384>(key, data),
            SHA512 => sign::<Sha512>(key, data),
            _ => VALUE_UNDEFINED,
        };
    }
    let Some(sig) = (unsafe { buffer_source(sig) }) else {
        return VALUE_UNDEFINED;
    };
    let ok = match mode & !VERIFY {
        SHA256 => verify::<Sha256>(key, data, sig),
        SHA384 => verify::<Sha384>(key, data, sig),
        SHA512 => verify::<Sha512>(key, data, sig),
        _ => return VALUE_UNDEFINED,
    };
    if ok { VALUE_TRUE } else { VALUE_FALSE }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// RFC 4231 test case 2 ("Jefe"): a signature verifies, a changed or
    /// truncated one does not.
    #[test]
    fn rfc_4231_case_2_verifies() {
        let (key, data) = (
            b"Jefe".as_slice(),
            b"what do ya want for nothing?".as_slice(),
        );
        let want = unhex("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert!(verify::<Sha256>(key, data, &want));
        assert!(!verify::<Sha256>(key, data, &want[..16]));
        assert!(!verify::<Sha256>(key, data, &[]));
        let mut bad = want.clone();
        bad[31] ^= 1;
        assert!(!verify::<Sha256>(key, data, &bad));
        let want512 = unhex(
            "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737",
        );
        assert!(verify::<Sha512>(key, data, &want512));
        assert!(!verify::<Sha384>(key, data, &want512[..48]));
    }
}

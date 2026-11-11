//! `SubtleCrypto.encrypt` / `decrypt` for AES-GCM (Web Crypto §29.4):
//! the operation itself, once the injected class has run every WebIDL
//! conversion, the normalization and the key checks.

use torajs_anyvalue::nanbox::{AnyValue, VALUE_UNDEFINED};
use torajs_buffer::arraybuffer::{buffer_source, mint};
use torajs_crypto::aead::TAG_LEN;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::ct::zeroize::zeroize;
use torajs_crypto::gcm::{Aes128Gcm, Aes192Gcm, Aes256Gcm};

/// The bit of `mode` that asks for a decryption; the low bits are the
/// tag length in bytes.
const DECRYPT: u8 = 32;

/// Seals or opens `data` under `key` (raw bytes of 16, 24 or 32), with
/// `tag_len` the bytes of tag appended to or taken off the ciphertext.
fn run(
    key: &[u8],
    iv: &[u8],
    aad: &[u8],
    data: &[u8],
    tag_len: usize,
    open: bool,
) -> Option<Vec<u8>> {
    macro_rules! with_key {
        ($ty:ty) => {{
            let k = <$ty>::new(key.try_into().ok()?, CpuFeatures::compile_time());
            if open {
                let split = data.len().checked_sub(tag_len)?;
                let (ct, tag) = data.split_at(split);
                let mut buf = ct.to_vec();
                k.open_with_iv_truncated(iv, aad, &mut buf, tag).ok()?;
                Some(buf)
            } else {
                let mut buf = Vec::with_capacity(data.len() + tag_len);
                buf.extend_from_slice(data);
                let Ok(tag) = k.seal_with_iv(iv, aad, &mut buf) else {
                    zeroize(&mut buf);
                    return None;
                };
                buf.extend_from_slice(&tag[..tag_len]);
                Some(buf)
            }
        }};
    }
    match key.len() {
        16 => with_key!(Aes128Gcm),
        24 => with_key!(Aes192Gcm),
        32 => with_key!(Aes256Gcm),
        _ => None,
    }
}

/// AES-GCM over `data`'s bytes as a new ArrayBuffer: the ciphertext with
/// its tag appended, or the plaintext of a ciphertext whose tag ends it.
/// `mode` is the tag length in bytes (4, 8 or 12 to 16), plus 32 for a
/// decryption. `key` holds the raw key bytes; `aad` is `undefined` for
/// none. Answers `undefined` without a pending throw for every failure
/// the operation reports as an OperationError (an empty IV, a length
/// past the limits, a ciphertext shorter than its tag, a tag that does
/// not match); a pending RangeError when the result cannot be allocated.
///
/// # Safety
/// `key`, `iv`, `aad` and `data` are live AnyValues (borrowed), each a
/// BufferSource except an `undefined` `aad`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_subtle_aes_gcm(
    mode: f64,
    key: AnyValue,
    iv: AnyValue,
    aad: AnyValue,
    data: AnyValue,
) -> AnyValue {
    let mode = mode as u8;
    let tag_len = usize::from(mode & !DECRYPT);
    let open = mode & DECRYPT != 0;
    let (Some(key), Some(iv), Some(data)) =
        (unsafe { (buffer_source(key), buffer_source(iv), buffer_source(data)) })
    else {
        return VALUE_UNDEFINED;
    };
    let aad = if aad == VALUE_UNDEFINED {
        Some(&[][..])
    } else {
        unsafe { buffer_source(aad) }
    };
    let Some(aad) = aad else {
        return VALUE_UNDEFINED;
    };
    if !(4..=TAG_LEN).contains(&tag_len) {
        return VALUE_UNDEFINED;
    }
    let Some(mut out) = run(key, iv, aad, data, tag_len, open) else {
        return VALUE_UNDEFINED;
    };
    let v = unsafe { mint(&out) };
    // a plaintext, or a ciphertext the program may never see if the
    // allocation failed
    zeroize(&mut out);
    v
}

#[cfg(test)]
mod tests {
    use super::run;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// McGrew and Viega test case 4 (AES-128, 60-byte plaintext, AAD).
    #[test]
    fn test_case_4_round_trips_with_every_tag_length() {
        let key = unhex("feffe9928665731c6d6a8f9467308308");
        let iv = unhex("cafebabefacedbaddecaf888");
        let aad = unhex("feedfacedeadbeeffeedfacedeadbeefabaddad2");
        let pt = unhex(
            "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
        );
        let tag = unhex("5bc94fbc3221a5db94fae95ae7121a47");
        for tag_len in [4, 8, 12, 13, 14, 15, 16] {
            let sealed = run(&key, &iv, &aad, &pt, tag_len, false).unwrap();
            assert_eq!(sealed.len(), pt.len() + tag_len);
            assert_eq!(&sealed[pt.len()..], &tag[..tag_len]);
            assert_eq!(run(&key, &iv, &aad, &sealed, tag_len, true).unwrap(), pt);
            let mut bad = sealed.clone();
            bad[0] ^= 1;
            assert!(run(&key, &iv, &aad, &bad, tag_len, true).is_none());
        }
        assert!(run(&key, &[], &aad, &pt, 16, false).is_none());
        assert!(run(&key, &iv, &aad, &tag[..15], 16, true).is_none());
        assert!(run(&key[..15], &iv, &aad, &pt, 16, false).is_none());
    }
}

//! Signature generation: RSASSA-PSS (RFC 8017 §8.1.1) with EMSA-PSS-ENCODE
//! (§9.1.1) and RSASSA-PKCS1-v1_5 (§8.2.1) with EMSA-PKCS1-v1_5 (§9.2).
#![forbid(unsafe_code)]

use core::fmt;

use super::private::PrivateKey;
use super::{MAX_MODULUS_BITS, pkcs1v15, pss};
use crate::Digest;
use crate::bn::nat::Nat;
use crate::rand::{EntropyError, EntropySource};

const MAX_LEN: usize = MAX_MODULUS_BITS / 8;

/// Signing failed; nothing was written to the output.
///
/// ```
/// use torajs_crypto::rsa::SignError;
///
/// assert_eq!(SignError::BufferTooSmall.to_string(), "RSA signature buffer too small");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SignError {
    /// The output buffer is shorter than the modulus length.
    BufferTooSmall,
    /// The salt does not fit with the hash in the encoded message
    /// (RFC 8017 §9.1.1 step 3: `emLen < hLen + sLen + 2`).
    SaltTooLong,
    /// The entropy source failed, or kept returning bytes that could not
    /// be used as a blinding factor (128 draws in a row).
    Entropy,
    /// The computed signature did not verify under the public key: the
    /// computation was disturbed (a hardware or memory fault). Such a
    /// signature would reveal a prime factor of the modulus, so it is
    /// discarded.
    Fault,
}

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SignError::BufferTooSmall => "RSA signature buffer too small",
            SignError::SaltTooLong => "RSA-PSS salt too long for the modulus",
            SignError::Entropy => "entropy source failed",
            SignError::Fault => "RSA signature failed its check against the public key",
        })
    }
}

impl core::error::Error for SignError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            SignError::Entropy => Some(&EntropyError),
            _ => None,
        }
    }
}

impl From<EntropyError> for SignError {
    fn from(_: EntropyError) -> Self {
        SignError::Entropy
    }
}

impl PrivateKey {
    /// Signs the already computed hash `digest` of a message with
    /// RSASSA-PSS (RFC 8017 §8.1.1): MGF1 over the same hash, trailer
    /// `0xbc`, and a salt of `salt_len` bytes drawn from `rng`. TLS 1.3
    /// requires `salt_len` to be the hash length (RFC 8446 §4.2.3). The
    /// signature, [`modulus_len`](Self::modulus_len) bytes, is written to
    /// the start of `sig` and its length returned.
    ///
    /// The private-key operation is blinded with randomness from `rng`
    /// and its result checked against the public key before anything is
    /// written; the secret components take part only in constant-time
    /// code.
    ///
    /// # Errors
    ///
    /// - [`SignError::BufferTooSmall`] when `sig` is shorter than the
    ///   modulus length,
    /// - [`SignError::SaltTooLong`] when the salt and the hash do not fit
    ///   in the encoded message,
    /// - [`SignError::Entropy`] when `rng` fails,
    /// - [`SignError::Fault`] when the check against the public key fails.
    ///
    /// See [`PrivateKey`] for an example.
    pub fn sign_pss<D: Digest>(
        &self,
        digest: &D::Output,
        salt_len: usize,
        rng: &mut impl EntropySource,
        sig: &mut [u8],
    ) -> Result<usize, SignError> {
        let mut salt = [0u8; MAX_LEN];
        let salt = salt.get_mut(..salt_len).ok_or(SignError::SaltTooLong)?;
        rng.fill(salt)?;
        self.sign_pss_with_salt::<D>(digest.as_ref(), salt, rng, sig)
    }

    /// [`sign_pss`](Self::sign_pss) with the salt given.
    pub(super) fn sign_pss_with_salt<D: Digest>(
        &self,
        m_hash: &[u8],
        salt: &[u8],
        rng: &mut impl EntropySource,
        sig: &mut [u8],
    ) -> Result<usize, SignError> {
        let k = self.modulus_len();
        if sig.len() < k {
            return Err(SignError::BufferTooSmall);
        }
        let mut buf = [0u8; MAX_LEN];
        let buf = &mut buf[..k];
        let em_bits = self.public_key().modulus.modulus().bits() - 1;
        // emLen is k - 1 when modBits - 1 is a multiple of 8; the top byte
        // then stays zero
        let em = &mut buf[k - em_bits.div_ceil(8)..];
        encode_pss::<D>(m_hash, salt, em, em_bits)?;
        self.finish(buf, rng, &mut sig[..k])?;
        Ok(k)
    }

    /// Signs the already computed hash `digest` of a message with
    /// RSASSA-PKCS1-v1_5 (RFC 8017 §8.2.1), the `DigestInfo` of §9.2 with
    /// the `NULL` parameters. The signature, [`modulus_len`](Self::modulus_len)
    /// bytes, is written to the start of `sig` and its length returned.
    /// The encoding is deterministic; `rng` only blinds the private-key
    /// operation, as in [`sign_pss`](Self::sign_pss).
    ///
    /// # Errors
    ///
    /// - [`SignError::BufferTooSmall`] when `sig` is shorter than the
    ///   modulus length,
    /// - [`SignError::Entropy`] when `rng` fails,
    /// - [`SignError::Fault`] when the check against the public key fails.
    ///
    /// See [`PrivateKey`] for an example.
    pub fn sign_pkcs1v15<D: Digest>(
        &self,
        digest: &D::Output,
        rng: &mut impl EntropySource,
        sig: &mut [u8],
    ) -> Result<usize, SignError> {
        let k = self.modulus_len();
        if sig.len() < k {
            return Err(SignError::BufferTooSmall);
        }
        let mut em = [0u8; MAX_LEN];
        let em = &mut em[..k];
        pkcs1v15::encode::<D>(digest.as_ref(), em);
        self.finish(em, rng, &mut sig[..k])?;
        Ok(k)
    }

    /// RSASP1 on the `k`-byte encoded message `em` (below `n`: its top
    /// bits are cleared by both encodings) into `sig`, `k` bytes.
    fn finish(
        &self,
        em: &[u8],
        rng: &mut impl EntropySource,
        sig: &mut [u8],
    ) -> Result<(), SignError> {
        let n_len = self.public_key().modulus.len();
        let m = Nat::from_be_bytes_padded(em, n_len).expect("k bytes fit in the limbs of n");
        let mut s = self.sign_raw(&m, rng)?.ok_or(SignError::Fault)?;
        s.encode_be(sig);
        s.wipe();
        Ok(())
    }
}

/// EMSA-PSS-ENCODE (RFC 8017 §9.1.1, steps 3 to 12) of `m_hash` with
/// `salt` into all of `em`, an encoded message of `em_bits` bits.
fn encode_pss<D: Digest>(
    m_hash: &[u8],
    salt: &[u8],
    em: &mut [u8],
    em_bits: usize,
) -> Result<(), SignError> {
    let h_len = D::OUTPUT_LEN;
    let em_len = em.len();
    if em_len < h_len + salt.len() + 2 {
        return Err(SignError::SaltTooLong);
    }
    let h = D::new().chain(&[0; 8]).chain(m_hash).chain(salt).finish();
    let (db, rest) = em.split_at_mut(em_len - h_len - 1);
    // DB = PS || 0x01 || salt
    let (ps, tail) = db.split_at_mut(db.len() - salt.len() - 1);
    ps.fill(0);
    tail[0] = 0x01;
    tail[1..].copy_from_slice(salt);
    pss::mgf1_xor::<D>(h.as_ref(), db);
    db[0] &= 0xff >> (8 * em_len - em_bits);
    rest[..h_len].copy_from_slice(h.as_ref());
    rest[h_len] = 0xbc;
    Ok(())
}

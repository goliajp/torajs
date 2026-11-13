//! The public ECDSA types of one curve, generated into the curve's
//! `ecdsa` submodule by [`curve_signature!`].
#![forbid(unsafe_code)]

/// Generates `MAX_DER_LEN`, `InvalidSignature`, `Signature`,
/// `PublicKey::verify` and `SecretKey::sign` for `$curve` with
/// `$limbs`-limb scalars; the parent module holds the
/// [`curve_keys!`](super::keys::curve_keys) items. `$bits` is the bit
/// length of the group order; the signing nonces use HMAC over `$hash`,
/// named `$hash_name` in the docs; `$module` is the module path in
/// examples.
macro_rules! curve_signature {
    (
        $curve:ident,
        $limbs:literal,
        $bits:literal,
        $name:literal,
        $hash:ty,
        $hash_name:literal,
        $module:literal
    ) => {
        use core::fmt;

        use super::{ELEMENT_LEN, PublicKey, SecretKey};
        use $crate::ct::zeroize::zeroize;
        use $crate::ec::{Curve, der, sig, sign};
        use $crate::rand::{EntropyError, EntropySource};

        /// Upper bound on the length of a DER-encoded [`Signature`]: the sequence
        /// header and two integers of up to `ELEMENT_LEN + 1` bytes with their
        /// headers.
        pub const MAX_DER_LEN: usize = 2 + 2 * (3 + ELEMENT_LEN);

        /// The signature was rejected: it is not strict DER or not
        /// `2 * ELEMENT_LEN` bytes, `r` or `s` lies outside `[1, n - 1]`, or it
        /// does not match the public key and digest. The cases share one error.
        ///
        /// ```
        #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, InvalidSignature, Signature};")]
        ///
        /// // r = s = 0 is outside [1, n - 1]
        /// assert_eq!(Signature::from_bytes(&[0; 2 * ELEMENT_LEN]), Err(InvalidSignature));
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct InvalidSignature;

        impl fmt::Display for InvalidSignature {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!("invalid ", $name, " signature"))
            }
        }

        impl core::error::Error for InvalidSignature {}

        /// An ECDSA signature `(r, s)` with both values in `[1, n - 1]`. Public
        /// data.
        ///
        #[doc = concat!("See the [module documentation](crate::", $module, ") for an example.")]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct Signature {
            // big-endian
            r: [u8; ELEMENT_LEN],
            s: [u8; ELEMENT_LEN],
        }

        impl Signature {
            /// Reads the IEEE P1363 form used by WebCrypto: `r || s`, each
            /// `ELEMENT_LEN` big-endian bytes.
            ///
            /// # Errors
            ///
            /// [`InvalidSignature`] when `r` or `s` is zero or not below `n`.
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, Signature};")]
            ///
            /// let sig = Signature::from_bytes(&[1; 2 * ELEMENT_LEN])?;
            /// assert_eq!(sig.to_bytes(), [1; 2 * ELEMENT_LEN]);
            /// // r = s = 0 is outside [1, n - 1]
            /// assert!(Signature::from_bytes(&[0; 2 * ELEMENT_LEN]).is_err());
            #[doc = concat!("# Ok::<(), torajs_crypto::", $module, "::InvalidSignature>(())")]
            /// ```
            pub fn from_bytes(bytes: &[u8; 2 * ELEMENT_LEN]) -> Result<Self, InvalidSignature> {
                let (r, s) = bytes.split_at(ELEMENT_LEN);
                Self::from_parts(r, s)
            }

            /// The IEEE P1363 form, `r || s`.
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, MAX_DER_LEN, Signature};")]
            ///
            /// // the same signature read from DER and written as r || s
            /// let sig = Signature::from_bytes(&[2; 2 * ELEMENT_LEN])?;
            /// let mut buf = [0u8; MAX_DER_LEN];
            /// let from_der = Signature::from_der(sig.to_der(&mut buf))?;
            /// assert_eq!(from_der.to_bytes(), [2; 2 * ELEMENT_LEN]);
            #[doc = concat!("# Ok::<(), torajs_crypto::", $module, "::InvalidSignature>(())")]
            /// ```
            #[must_use]
            pub fn to_bytes(&self) -> [u8; 2 * ELEMENT_LEN] {
                let mut out = [0u8; 2 * ELEMENT_LEN];
                out[..ELEMENT_LEN].copy_from_slice(&self.r);
                out[ELEMENT_LEN..].copy_from_slice(&self.s);
                out
            }

            /// Reads the DER `ECDSA-Sig-Value` (`SEQUENCE { r INTEGER, s INTEGER }`,
            /// SEC1 v2 §C.5), the form of TLS 1.3 CertificateVerify and X.509.
            ///
            /// # Errors
            ///
            /// [`InvalidSignature`] for any BER that is not DER (long or
            /// indefinite lengths where the short form fits, redundant leading
            /// zeros), negative integers, other tags, bytes after the sequence,
            /// and `r` or `s` that is zero or not below `n`.
            pub fn from_der(der: &[u8]) -> Result<Self, InvalidSignature> {
                let (r, s) = der::decode(der, ELEMENT_LEN).ok_or(InvalidSignature)?;
                Self::from_parts(r, s)
            }

            /// Writes the DER encoding to `out` and returns the part written, at
            /// most [`MAX_DER_LEN`] bytes.
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, MAX_DER_LEN, Signature};")]
            ///
            /// let sig = Signature::from_bytes(&[1; 2 * ELEMENT_LEN])?;
            /// let mut buf = [0u8; MAX_DER_LEN];
            /// let der = sig.to_der(&mut buf);
            /// // SEQUENCE { INTEGER r, INTEGER s }
            /// assert_eq!(der[0], 0x30);
            /// assert_eq!(Signature::from_der(der)?, sig);
            #[doc = concat!("# Ok::<(), torajs_crypto::", $module, "::InvalidSignature>(())")]
            /// ```
            #[must_use]
            pub fn to_der<'a>(&self, out: &'a mut [u8; MAX_DER_LEN]) -> &'a [u8] {
                let n = der::encode(&self.r, &self.s, out);
                &out[..n]
            }

            /// Big-endian magnitudes of at most `ELEMENT_LEN` bytes each.
            fn from_parts(r: &[u8], s: &[u8]) -> Result<Self, InvalidSignature> {
                let mut out = Signature {
                    r: [0; ELEMENT_LEN],
                    s: [0; ELEMENT_LEN],
                };
                out.r[ELEMENT_LEN - r.len()..].copy_from_slice(r);
                out.s[ELEMENT_LEN - s.len()..].copy_from_slice(s);
                for v in [&out.r, &out.s] {
                    sig::decode_scalar::<$curve, $limbs>(v).ok_or(InvalidSignature)?;
                }
                Ok(out)
            }
        }

        impl TryFrom<&[u8; 2 * ELEMENT_LEN]> for Signature {
            type Error = InvalidSignature;

            fn try_from(bytes: &[u8; 2 * ELEMENT_LEN]) -> Result<Self, InvalidSignature> {
                Self::from_bytes(bytes)
            }
        }

        impl PublicKey {
            /// Verifies an ECDSA signature over `digest`, the already-hashed
            #[doc = concat!("message. The leftmost ", stringify!($bits), " bits of a longer digest are used and a")]
            /// shorter one is taken whole (FIPS 186-5 §6.4.2); the value is
            /// reduced mod `n`.
            ///
            /// Signatures, digests and public keys are public; verification makes
            /// no constant-time claim.
            ///
            /// # Errors
            ///
            /// [`InvalidSignature`] when the signature does not match.
            pub fn verify(&self, digest: &[u8], sig: &Signature) -> Result<(), InvalidSignature> {
                let order = &$curve::ORDER;
                // the range of r and s was checked when the signature was built
                let (r, _) = order.decode_be(&sig.r);
                let (s, _) = order.decode_be(&sig.s);
                sig::verify(&self.point(), digest, &r, &s)
                    .then_some(())
                    .ok_or(InvalidSignature)
            }
        }

        impl SecretKey {
            /// Signs `digest`, the already-hashed message, with ECDSA (FIPS 186-5
            /// §6.4.1). The digest is read as in [`PublicKey::verify`].
            ///
            #[doc = concat!("The nonce is derived by RFC 6979 with HMAC-", $hash_name, " from the key and")]
            /// the digest, with 32 bytes from `rng` mixed in as the additional
            /// data of §3.6: a broken or repeating source still gives distinct
            /// nonces for distinct digests, and fresh bytes keep the nonce from
            /// being a fixed function of the inputs, which fault attacks on
            /// purely deterministic signing exploit. `s` is not normalized to the
            /// lower half of the range.
            ///
            /// The private key and the nonce take part only in constant-time
            /// code.
            ///
            /// # Errors
            ///
            /// [`EntropyError`] when the source fails; nothing is signed.
            pub fn sign(
                &self,
                digest: &[u8],
                rng: &mut impl EntropySource,
            ) -> Result<Signature, EntropyError> {
                let mut extra = [0u8; 32];
                let filled = rng.fill(&mut extra);
                let sig = filled.map(|()| self.sign_with_extra(digest, Some(&extra)));
                zeroize(&mut extra);
                sig
            }

            /// Signs `digest` with RFC 6979 nonces and `extra` as the additional
            /// data `k'`; with `None` this is the deterministic signature of
            #[doc = concat!("RFC 6979 §3.2 when the message hash is ", $hash_name, ".")]
            pub(crate) fn sign_with_extra(&self, digest: &[u8], extra: Option<&[u8]>) -> Signature {
                let order = &$curve::ORDER;
                let (r, s) = sign::sign::<$curve, $hash, $limbs>(&self.d, digest, extra);
                let mut out = Signature {
                    r: [0; ELEMENT_LEN],
                    s: [0; ELEMENT_LEN],
                };
                order.encode_be(&r, &mut out.r);
                order.encode_be(&s, &mut out.s);
                out
            }
        }
    };
}

pub(crate) use curve_signature;

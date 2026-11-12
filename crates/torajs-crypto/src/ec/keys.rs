//! The public Diffie-Hellman types of one curve, generated into the
//! curve's module by [`curve_keys!`] so every curve has the same API on
//! top of the generic arithmetic.
#![forbid(unsafe_code)]

/// Generates `ELEMENT_LEN`, `UNCOMPRESSED_LEN`, the key errors,
/// `PublicKey`, `SecretKey` and `SharedSecret` for `$curve`, whose
/// elements are `$limbs` limbs and `$len` bytes; `$name` is the curve's
/// name in messages and docs, `$module` the module path in examples.
macro_rules! curve_keys {
    ($curve:ident, $limbs:literal, $len:literal, $name:literal, $module:literal) => {
        use core::fmt;

        use $crate::ct::zeroize::zeroize;
        use $crate::ec::Curve;
        use $crate::ec::mul::{into_affine, scalar_mul};
        use $crate::ec::point::Projective;
        use $crate::ec::sec1;
        use $crate::rand::{EntropyError, EntropySource};

        type Point = Projective<$curve, $limbs>;

        /// Length in bytes of a field element or a scalar.
        pub const ELEMENT_LEN: usize = $len;

        /// Length in bytes of an uncompressed SEC1 point, `0x04 || x || y`.
        pub const UNCOMPRESSED_LEN: usize = 1 + 2 * ELEMENT_LEN;

        #[doc = concat!("The bytes are not a ", $name, " public key: wrong length or tag, a")]
        /// coordinate of `p` or more, a point off the curve, or the point at
        /// infinity.
        ///
        /// ```
        #[doc = concat!("use torajs_crypto::", $module, "::{InvalidPublicKey, PublicKey};")]
        ///
        /// // 0x00 is the SEC1 encoding of the point at infinity
        /// assert_eq!(PublicKey::from_sec1(&[0x00]), Err(InvalidPublicKey));
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct InvalidPublicKey;

        impl fmt::Display for InvalidPublicKey {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!("invalid ", $name, " public key"))
            }
        }

        impl core::error::Error for InvalidPublicKey {}

        #[doc = concat!("The bytes are not a ", $name, " private key: the value is zero or not below")]
        /// the group order `n`.
        ///
        /// ```
        #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, InvalidSecretKey, SecretKey};")]
        ///
        /// let all_ones = SecretKey::from_bytes(&[0xff; ELEMENT_LEN]);
        /// assert!(matches!(all_ones, Err(InvalidSecretKey)));
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct InvalidSecretKey;

        impl fmt::Display for InvalidSecretKey {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!("invalid ", $name, " private key"))
            }
        }

        impl core::error::Error for InvalidSecretKey {}

        #[doc = concat!("A ", $name, " public key: a point on the curve other than the point at")]
        /// infinity. Public data.
        ///
        #[doc = concat!("See the [module documentation](crate::", $module, ") for an example.")]
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct PublicKey {
            // affine coordinates in Montgomery form
            x: [u64; $limbs],
            y: [u64; $limbs],
        }

        impl fmt::Debug for PublicKey {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("PublicKey(")?;
                for b in self.to_sec1_uncompressed() {
                    write!(f, "{b:02x}")?;
                }
                f.write_str(")")
            }
        }

        impl PublicKey {
            /// Decodes a SEC1 point (SEC1 v2 §2.3.4): `0x04 || x || y`
            /// ([`UNCOMPRESSED_LEN`] bytes) or `0x02 || x` / `0x03 || x`
            /// (`1 + ELEMENT_LEN` bytes, the tag giving the parity of y).
            ///
            /// # Errors
            ///
            /// [`InvalidPublicKey`] for any other length or tag (the one-byte
            /// encoding `0x00` of the point at infinity included), a coordinate of
            /// `p` or more, a compressed `x` with no point on the curve, and an
            /// uncompressed point that does not satisfy the curve equation.
            pub fn from_sec1(bytes: &[u8]) -> Result<Self, InvalidPublicKey> {
                let p = sec1::decode::<$curve, $limbs>(bytes).ok_or(InvalidPublicKey)?;
                Ok(PublicKey { x: p.x, y: p.y })
            }

            /// Encodes the key as an uncompressed SEC1 point, the form TLS 1.3
            /// key shares use.
            #[must_use]
            pub fn to_sec1_uncompressed(&self) -> [u8; UNCOMPRESSED_LEN] {
                let mut out = [0u8; UNCOMPRESSED_LEN];
                sec1::encode_uncompressed::<$curve, $limbs>(&self.x, &self.y, &mut out);
                out
            }

            fn point(&self) -> Point {
                Point::from_affine(self.x, self.y)
            }
        }

        #[doc = concat!("A ", $name, " private key, a scalar in `[1, n - 1]`. Wiped on drop; a")]
        /// clone holds its own copy, wiped when that copy drops.
        ///
        #[doc = concat!("See the [module documentation](crate::", $module, ") for an example.")]
        #[derive(Clone)]
        pub struct SecretKey {
            // little-endian limbs, not in Montgomery form
            d: [u64; $limbs],
        }

        impl fmt::Debug for SecretKey {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("SecretKey")
            }
        }

        impl Drop for SecretKey {
            fn drop(&mut self) {
                zeroize(&mut self.d);
            }
        }

        impl SecretKey {
            /// Draws a key from `rng` by rejection sampling (FIPS 186-5 A.2.2):
            #[doc = concat!(stringify!($len), " random bytes are taken as a big-endian integer and drawn again")]
            /// while it is zero or not below `n`, which happens with probability
            /// below `2^-32` per draw.
            ///
            /// # Errors
            ///
            /// [`EntropyError`] when the source fails; nothing is kept from it.
            pub fn generate(rng: &mut impl EntropySource) -> Result<Self, EntropyError> {
                let mut buf = [0u8; ELEMENT_LEN];
                let key = loop {
                    if let Err(e) = rng.fill(&mut buf) {
                        break Err(e);
                    }
                    if let Ok(key) = Self::from_bytes(&buf) {
                        break Ok(key);
                    }
                };
                zeroize(&mut buf);
                key
            }

            /// Reads a big-endian scalar.
            ///
            /// # Errors
            ///
            /// [`InvalidSecretKey`] when the value is zero or `n` or more; it is
            /// not reduced. Only that verdict leaves the constant-time code.
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, SecretKey};")]
            ///
            /// let key = SecretKey::from_bytes(&[1; ELEMENT_LEN])?;
            /// assert_eq!(key.to_bytes(), [1; ELEMENT_LEN]);
            /// // zero is not a scalar in [1, n - 1]
            /// assert!(SecretKey::from_bytes(&[0; ELEMENT_LEN]).is_err());
            #[doc = concat!("# Ok::<(), torajs_crypto::", $module, "::InvalidSecretKey>(())")]
            /// ```
            pub fn from_bytes(bytes: &[u8; ELEMENT_LEN]) -> Result<Self, InvalidSecretKey> {
                let order = &$curve::ORDER;
                let (d, in_range) = order.decode_be(bytes);
                let key = SecretKey { d };
                if (in_range & !order.is_zero(&key.d)).reveal() {
                    Ok(key)
                } else {
                    Err(InvalidSecretKey)
                }
            }

            #[doc = concat!("The scalar as ", stringify!($len), " big-endian bytes.")]
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::", $module, "::{ELEMENT_LEN, SecretKey};")]
            ///
            /// let key = SecretKey::from_bytes(&[7; ELEMENT_LEN])?;
            /// let restored = SecretKey::from_bytes(&key.to_bytes())?;
            /// assert_eq!(restored.public_key(), key.public_key());
            #[doc = concat!("# Ok::<(), torajs_crypto::", $module, "::InvalidSecretKey>(())")]
            /// ```
            #[must_use]
            pub fn to_bytes(&self) -> [u8; ELEMENT_LEN] {
                let mut out = [0u8; ELEMENT_LEN];
                $curve::ORDER.encode_be(&self.d, &mut out);
                out
            }

            /// The public key, the scalar times the generator.
            #[must_use]
            pub fn public_key(&self) -> PublicKey {
                // d is in [1, n - 1], so the product is never the point at infinity
                let (x, y) = into_affine($curve::mul_base(&self.d));
                PublicKey { x, y }
            }

            /// Diffie-Hellman with a peer's public key: the x-coordinate of
            #[doc = concat!("`[d] Q`, ", stringify!($len), " big-endian bytes (SEC1 v2 §3.3.1, the TLS 1.3 shared")]
            /// secret of RFC 8446 §7.4.2). It cannot fail: `Q` lies in the group of
            /// prime order `n` and `d` is in `[1, n - 1]`, so the product is never
            /// the point at infinity.
            #[must_use]
            pub fn agree(&self, peer: &PublicKey) -> SharedSecret {
                let (mut x, mut y) = into_affine(scalar_mul(&peer.point(), &self.d));
                let mut plain = $curve::FIELD.leave_mont(&x);
                let mut out = [0u8; ELEMENT_LEN];
                $curve::FIELD.encode_be(&plain, &mut out);
                for c in [&mut x, &mut y, &mut plain] {
                    zeroize(c);
                }
                SharedSecret(out)
            }
        }

        impl TryFrom<&[u8; ELEMENT_LEN]> for SecretKey {
            type Error = InvalidSecretKey;

            fn try_from(bytes: &[u8; ELEMENT_LEN]) -> Result<Self, InvalidSecretKey> {
                Self::from_bytes(bytes)
            }
        }

        /// The output of a Diffie-Hellman exchange. Wiped on drop; a clone holds
        /// its own copy, wiped when that copy drops.
        ///
        #[doc = concat!("See the [module documentation](crate::", $module, ") for an example.")]
        #[derive(Clone)]
        pub struct SharedSecret([u8; ELEMENT_LEN]);

        impl fmt::Debug for SharedSecret {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("SharedSecret")
            }
        }

        impl Drop for SharedSecret {
            fn drop(&mut self) {
                zeroize(&mut self.0);
            }
        }

        impl SharedSecret {
            #[doc = concat!("The ", stringify!($len), " secret bytes, to be fed to a key derivation function.")]
            #[must_use]
            pub fn as_bytes(&self) -> &[u8; ELEMENT_LEN] {
                &self.0
            }
        }

        impl AsRef<[u8]> for SharedSecret {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }
    };
}

pub(crate) use curve_keys;

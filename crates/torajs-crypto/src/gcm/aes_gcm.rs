//! The public AES-GCM key types, one per key length, over [`Core`].
#![forbid(unsafe_code)]

use core::fmt;

use super::key::Core;
use crate::aead::{Aead, AeadError, NONCE_LEN, TAG_LEN, sealed};
use crate::cpu::CpuFeatures;

macro_rules! aes_gcm {
    ($name:ident, $len:literal, $bits:literal) => {
        #[doc = concat!("An AES-", $bits, "-GCM key.")]
        ///
        /// The round keys and the hash key are wiped on drop; `Debug`
        /// prints the type name only. A clone holds its own copy of the
        /// key schedule, wiped when that copy drops.
        ///
        /// ```
        /// use torajs_crypto::Aead;
        /// use torajs_crypto::cpu::CpuFeatures;
        #[doc = concat!("use torajs_crypto::gcm::", stringify!($name), ";")]
        ///
        #[doc = concat!("let key = ", stringify!($name), "::new(&[0x42; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
        /// let mut record = *b"hello";
        /// let tag = key.seal(&[0; 12], b"header", &mut record)?;
        /// key.open(&[0; 12], b"header", &mut record, &tag)?;
        /// assert_eq!(&record, b"hello");
        /// # Ok::<(), torajs_crypto::aead::AeadError>(())
        /// ```
        #[derive(Clone)]
        pub struct $name(Core);

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }

        impl $name {
            /// Key length in bytes.
            pub const KEY_LEN: usize = $len;

            #[doc = concat!("Expands a ", $bits, "-bit key. `cpu` selects the")]
            /// hardware path when it vouches for the AES and PMULL
            /// instructions; [`CpuFeatures::portable`] forces the portable
            /// code.
            #[must_use]
            pub fn new(key: &[u8; $len], cpu: CpuFeatures) -> Self {
                $name(Core::new(key, cpu))
            }

            /// [`Aead::seal`] with an IV of any non-zero length. A
            /// 12-byte IV gives the same result as [`Aead::seal`]; other
            /// lengths are hashed into the initial counter (SP 800-38D §7.1).
            ///
            /// # Errors
            ///
            /// [`AeadError`] when `iv` is empty or a length exceeds the
            /// SP 800-38D limits; `in_out` is left unchanged then.
            ///
            /// ```
            /// use torajs_crypto::cpu::CpuFeatures;
            #[doc = concat!("use torajs_crypto::gcm::", stringify!($name), ";")]
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[7; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let iv = [1u8; 16];
            /// let mut data = *b"payload";
            /// let tag = key.seal_with_iv(&iv, b"aad", &mut data)?;
            /// key.open_with_iv(&iv, b"aad", &mut data, &tag)?;
            /// assert_eq!(&data, b"payload");
            /// // an empty IV is refused
            /// assert!(key.seal_with_iv(&[], b"", &mut data).is_err());
            /// # Ok::<(), torajs_crypto::aead::AeadError>(())
            /// ```
            pub fn seal_with_iv(
                &self,
                iv: &[u8],
                aad: &[u8],
                in_out: &mut [u8],
            ) -> Result<[u8; TAG_LEN], AeadError> {
                self.0.seal(iv, aad, in_out)
            }

            /// [`Aead::open`] with an IV of any non-zero length.
            ///
            /// # Errors
            ///
            /// [`AeadError`] when the tag does not match, `iv` is empty or
            /// a length exceeds the limits; `in_out` is overwritten with
            /// zeros then.
            ///
            /// ```
            /// use torajs_crypto::cpu::CpuFeatures;
            #[doc = concat!("use torajs_crypto::gcm::", stringify!($name), ";")]
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[7; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let iv = [1u8; 8];
            /// let mut data = *b"payload";
            /// let tag = key.seal_with_iv(&iv, b"", &mut data)?;
            /// data[0] ^= 1;
            /// assert!(key.open_with_iv(&iv, b"", &mut data, &tag).is_err());
            /// assert_eq!(data, [0; 7]);
            /// # Ok::<(), torajs_crypto::aead::AeadError>(())
            /// ```
            pub fn open_with_iv(
                &self,
                iv: &[u8],
                aad: &[u8],
                in_out: &mut [u8],
                tag: &[u8; TAG_LEN],
            ) -> Result<(), AeadError> {
                self.0.open(iv, aad, in_out, tag)
            }

            /// [`Self::open_with_iv`] against a tag truncated to its
            /// leading bytes: 16, 15, 14, 13 or 12, or 8 or 4 for the
            /// uses SP 800-38D Appendix C allows them (§5.2.1.2). A tag
            /// from [`Self::seal_with_iv`] cut to that length verifies.
            ///
            /// # Errors
            ///
            /// [`AeadError`] when `tag` has another length, does not
            /// match, `iv` is empty or a length exceeds the limits;
            /// `in_out` is overwritten with zeros then.
            ///
            /// ```
            /// use torajs_crypto::cpu::CpuFeatures;
            #[doc = concat!("use torajs_crypto::gcm::", stringify!($name), ";")]
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[7; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let iv = [1u8; 12];
            /// let mut data = *b"payload";
            /// let tag = key.seal_with_iv(&iv, b"", &mut data)?;
            /// key.open_with_iv_truncated(&iv, b"", &mut data, &tag[..12])?;
            /// assert_eq!(&data, b"payload");
            /// // a length outside the list is refused
            /// assert!(key.open_with_iv_truncated(&iv, b"", &mut data, &tag[..10]).is_err());
            /// # Ok::<(), torajs_crypto::aead::AeadError>(())
            /// ```
            pub fn open_with_iv_truncated(
                &self,
                iv: &[u8],
                aad: &[u8],
                in_out: &mut [u8],
                tag: &[u8],
            ) -> Result<(), AeadError> {
                if !matches!(tag.len(), 4 | 8 | 12..=TAG_LEN) {
                    crate::ct::zeroize::zeroize(in_out);
                    return Err(AeadError);
                }
                self.0.open(iv, aad, in_out, tag)
            }
        }

        impl sealed::Sealed for $name {}

        impl Aead for $name {
            fn seal(
                &self,
                nonce: &[u8; NONCE_LEN],
                aad: &[u8],
                in_out: &mut [u8],
            ) -> Result<[u8; TAG_LEN], AeadError> {
                self.0.seal(nonce, aad, in_out)
            }

            fn open(
                &self,
                nonce: &[u8; NONCE_LEN],
                aad: &[u8],
                in_out: &mut [u8],
                tag: &[u8; TAG_LEN],
            ) -> Result<(), AeadError> {
                self.0.open(nonce, aad, in_out, tag)
            }
        }
    };
}

aes_gcm!(Aes128Gcm, 16, "128");
aes_gcm!(Aes192Gcm, 24, "192");
aes_gcm!(Aes256Gcm, 32, "256");

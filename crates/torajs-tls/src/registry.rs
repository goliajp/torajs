//! Code points of the handshake: [`NamedGroup`] (§4.2.7) and
//! [`SignatureScheme`] (§4.2.3).

use core::fmt;

macro_rules! code_points {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $($(#[$vmeta:meta])* $variant:ident = $code:literal, $iana:literal;)*
        }
    ) => {
        $(#[$meta])*
        #[non_exhaustive]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant,)*
        }

        impl $name {
            /// The two-byte code point.
            #[must_use]
            pub const fn code(self) -> u16 {
                match self {
                    $($name::$variant => $code,)*
                }
            }

            /// The value with code point `code`, or `None` for one this
            /// crate does not implement.
            #[must_use]
            pub const fn from_code(code: u16) -> Option<Self> {
                match code {
                    $($code => Some($name::$variant),)*
                    _ => None,
                }
            }
        }

        impl From<$name> for u16 {
            fn from(value: $name) -> u16 {
                value.code()
            }
        }

        impl TryFrom<u16> for $name {
            type Error = crate::error::Error;

            /// # Errors
            ///
            /// [`Error::IllegalParameter`](crate::Error::IllegalParameter)
            /// for a code point this crate does not implement.
            fn try_from(code: u16) -> Result<Self, crate::error::Error> {
                $name::from_code(code).ok_or(crate::error::Error::IllegalParameter)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(match self {
                    $($name::$variant => $iana,)*
                })
            }
        }
    };
}

code_points! {
    /// A group for (EC)DHE key exchange (§4.2.7): the groups this crate
    /// can compute a shared secret in.
    ///
    /// ```
    /// use torajs_tls::NamedGroup;
    ///
    /// assert_eq!(NamedGroup::X25519.code(), 0x001d);
    /// assert_eq!(NamedGroup::from_code(0x0017), Some(NamedGroup::Secp256r1));
    /// assert_eq!(NamedGroup::from_code(0x0018), Some(NamedGroup::Secp384r1));
    /// assert_eq!(NamedGroup::from_code(0x0019), None); // secp521r1
    /// assert_eq!(NamedGroup::try_from(0x001d), Ok(NamedGroup::X25519));
    /// ```
    pub enum NamedGroup {
        /// `secp256r1` (NIST P-256), 0x0017.
        Secp256r1 = 0x0017, "secp256r1";
        /// `secp384r1` (NIST P-384), 0x0018.
        Secp384r1 = 0x0018, "secp384r1";
        /// `x25519`, 0x001d.
        X25519 = 0x001d, "x25519";
    }
}

code_points! {
    /// A signature algorithm (§4.2.3) this crate can verify.
    ///
    /// The `rsa_pkcs1_*` schemes are offered for signatures in
    /// certificates only; §4.4.3 forbids them in `CertificateVerify`.
    ///
    /// ```
    /// use torajs_tls::SignatureScheme;
    ///
    /// assert_eq!(SignatureScheme::RsaPssRsaeSha256.code(), 0x0804);
    /// assert_eq!(SignatureScheme::EcdsaSecp256r1Sha256.to_string(), "ecdsa_secp256r1_sha256");
    /// assert_eq!(
    ///     SignatureScheme::try_from(0x0201), // rsa_pkcs1_sha1
    ///     Err(torajs_tls::Error::IllegalParameter),
    /// );
    /// ```
    pub enum SignatureScheme {
        /// `rsa_pkcs1_sha256`, 0x0401.
        RsaPkcs1Sha256 = 0x0401, "rsa_pkcs1_sha256";
        /// `rsa_pkcs1_sha384`, 0x0501.
        RsaPkcs1Sha384 = 0x0501, "rsa_pkcs1_sha384";
        /// `rsa_pkcs1_sha512`, 0x0601.
        RsaPkcs1Sha512 = 0x0601, "rsa_pkcs1_sha512";
        /// `ecdsa_secp256r1_sha256`, 0x0403.
        EcdsaSecp256r1Sha256 = 0x0403, "ecdsa_secp256r1_sha256";
        /// `ecdsa_secp384r1_sha384`, 0x0503.
        EcdsaSecp384r1Sha384 = 0x0503, "ecdsa_secp384r1_sha384";
        /// `rsa_pss_rsae_sha256`, 0x0804.
        RsaPssRsaeSha256 = 0x0804, "rsa_pss_rsae_sha256";
        /// `rsa_pss_rsae_sha384`, 0x0805.
        RsaPssRsaeSha384 = 0x0805, "rsa_pss_rsae_sha384";
        /// `rsa_pss_rsae_sha512`, 0x0806.
        RsaPssRsaeSha512 = 0x0806, "rsa_pss_rsae_sha512";
    }
}

impl NamedGroup {
    /// The groups a client offers unless configured otherwise, most
    /// preferred first: X25519, P-256, then P-384.
    pub const DEFAULT: &'static [NamedGroup] = &[
        NamedGroup::X25519,
        NamedGroup::Secp256r1,
        NamedGroup::Secp384r1,
    ];
}

impl SignatureScheme {
    /// Whether a `CertificateVerify` may be signed with the scheme: every
    /// one but the `rsa_pkcs1_*` schemes, which are for certificates only
    /// (§4.4.3).
    pub(crate) const fn signs_certificate_verify(self) -> bool {
        !matches!(
            self,
            SignatureScheme::RsaPkcs1Sha256
                | SignatureScheme::RsaPkcs1Sha384
                | SignatureScheme::RsaPkcs1Sha512
        )
    }

    /// Whether `schemes` can be offered or requested: not empty, no
    /// scheme twice, and at least one a `CertificateVerify` may use.
    pub(crate) fn usable_list(schemes: &[SignatureScheme]) -> bool {
        schemes.iter().any(|s| s.signs_certificate_verify())
            && schemes
                .iter()
                .enumerate()
                .all(|(i, s)| !schemes[..i].contains(s))
    }

    /// The schemes a client offers by default, most preferred first:
    /// ECDSA, then RSA-PSS, then PKCS #1 v1.5 for certificates.
    pub const DEFAULT: &'static [SignatureScheme] = &[
        SignatureScheme::EcdsaSecp256r1Sha256,
        SignatureScheme::EcdsaSecp384r1Sha384,
        SignatureScheme::RsaPssRsaeSha256,
        SignatureScheme::RsaPssRsaeSha384,
        SignatureScheme::RsaPssRsaeSha512,
        SignatureScheme::RsaPkcs1Sha256,
        SignatureScheme::RsaPkcs1Sha384,
        SignatureScheme::RsaPkcs1Sha512,
    ];
}

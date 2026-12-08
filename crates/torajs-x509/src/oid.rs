//! Object identifiers the crate recognizes, as the contents octets of their
//! DER encoding (no tag, no length), so they compare byte for byte with the
//! output of [`Reader::read_oid`](crate::der::Reader::read_oid).
//!
//! ```
//! use torajs_x509::der::Reader;
//! use torajs_x509::oid;
//!
//! let encoded = [0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
//! let id = Reader::read_all(&encoded, |r| r.read_oid())?;
//! assert_eq!(id, oid::SECP256R1);
//! # Ok::<(), torajs_x509::Error>(())
//! ```

/// `id-ecPublicKey`, 1.2.840.10045.2.1 (RFC 5480 §2.1.1).
pub const EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];

/// `secp256r1` (P-256), 1.2.840.10045.3.1.7 (RFC 5480 §2.1.1.1).
pub const SECP256R1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

/// `secp384r1` (P-384), 1.3.132.0.34 (RFC 5480 §2.1.1.1).
pub const SECP384R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x22];

/// `rsaEncryption`, 1.2.840.113549.1.1.1 (RFC 3279 §2.3.1).
pub const RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];

/// `id-RSASSA-PSS`, 1.2.840.113549.1.1.10 (RFC 4055 §3.1).
pub const RSASSA_PSS: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a];

/// `id-mgf1`, 1.2.840.113549.1.1.8 (RFC 4055 §2.2).
pub const MGF1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x08];

/// `sha256WithRSAEncryption`, 1.2.840.113549.1.1.11 (RFC 4055 §5).
pub const SHA256_WITH_RSA_ENCRYPTION: &[u8] =
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];

/// `sha384WithRSAEncryption`, 1.2.840.113549.1.1.12 (RFC 4055 §5).
pub const SHA384_WITH_RSA_ENCRYPTION: &[u8] =
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c];

/// `sha512WithRSAEncryption`, 1.2.840.113549.1.1.13 (RFC 4055 §5).
pub const SHA512_WITH_RSA_ENCRYPTION: &[u8] =
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d];

/// `ecdsa-with-SHA256`, 1.2.840.10045.4.3.2 (RFC 5758 §3.2).
pub const ECDSA_WITH_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];

/// `ecdsa-with-SHA384`, 1.2.840.10045.4.3.3 (RFC 5758 §3.2).
pub const ECDSA_WITH_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03];

/// `ecdsa-with-SHA512`, 1.2.840.10045.4.3.4 (RFC 5758 §3.2).
pub const ECDSA_WITH_SHA512: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x04];

/// `id-sha256`, 2.16.840.1.101.3.4.2.1 (RFC 4055 §2.1).
pub const SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];

/// `id-sha384`, 2.16.840.1.101.3.4.2.2 (RFC 4055 §2.1).
pub const SHA384: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02];

/// `id-sha512`, 2.16.840.1.101.3.4.2.3 (RFC 4055 §2.1).
pub const SHA512: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];

/// `id-ce-subjectKeyIdentifier`, 2.5.29.14 (RFC 5280 §4.2.1.2).
pub const SUBJECT_KEY_IDENTIFIER: &[u8] = &[0x55, 0x1d, 0x0e];

/// `id-ce-keyUsage`, 2.5.29.15 (RFC 5280 §4.2.1.3).
pub const KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x0f];

/// `id-ce-subjectAltName`, 2.5.29.17 (RFC 5280 §4.2.1.6).
pub const SUBJECT_ALT_NAME: &[u8] = &[0x55, 0x1d, 0x11];

/// `id-ce-basicConstraints`, 2.5.29.19 (RFC 5280 §4.2.1.9).
pub const BASIC_CONSTRAINTS: &[u8] = &[0x55, 0x1d, 0x13];

/// `id-ce-nameConstraints`, 2.5.29.30 (RFC 5280 §4.2.1.10).
pub const NAME_CONSTRAINTS: &[u8] = &[0x55, 0x1d, 0x1e];

/// `id-ce-authorityKeyIdentifier`, 2.5.29.35 (RFC 5280 §4.2.1.1).
pub const AUTHORITY_KEY_IDENTIFIER: &[u8] = &[0x55, 0x1d, 0x23];

/// `id-ce-extKeyUsage`, 2.5.29.37 (RFC 5280 §4.2.1.12).
pub const EXTENDED_KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x25];

/// `anyExtendedKeyUsage`, 2.5.29.37.0 (RFC 5280 §4.2.1.12).
pub const ANY_EXTENDED_KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x25, 0x00];

/// `id-kp-serverAuth`, 1.3.6.1.5.5.7.3.1 (RFC 5280 §4.2.1.12).
pub const KP_SERVER_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];

/// `id-kp-clientAuth`, 1.3.6.1.5.5.7.3.2 (RFC 5280 §4.2.1.12).
pub const KP_CLIENT_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02];

/// `id-kp-emailProtection`, 1.3.6.1.5.5.7.3.4 (RFC 5280 §4.2.1.12).
pub const KP_EMAIL_PROTECTION: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x04];

/// `id-kp-timeStamping`, 1.3.6.1.5.5.7.3.8 (RFC 5280 §4.2.1.12).
pub const KP_TIME_STAMPING: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x08];

/// `id-kp-documentSigning`, 1.3.6.1.5.5.7.3.36 (RFC 9336 §3).
pub const KP_DOCUMENT_SIGNING: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x24];

/// Adobe Authentic Documents Trust, 1.2.840.113583.1.1.5.
pub const ADOBE_AUTHENTIC_DOCUMENTS_TRUST: &[u8] =
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x2f, 0x01, 0x01, 0x05];

/// Microsoft `szOID_KP_DOCUMENT_SIGNING`, 1.3.6.1.4.1.311.10.3.12.
pub const MS_KP_DOCUMENT_SIGNING: &[u8] =
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x0a, 0x03, 0x0c];

//! Decoders for the certificate extensions that path validation reads:
//! basic constraints, key usage and extended key usage.
//!
//! Each decoder takes the extension value as [`Cert`](crate::Cert) holds
//! it: the contents of the `extnValue` `OCTET STRING`, which is the DER
//! encoding of the extension's own type.
//!
//! ```
//! use torajs_x509::ext::{BasicConstraints, ExtendedKeyUsage, KeyUsage};
//! use torajs_x509::oid;
//!
//! // BasicConstraints ::= SEQUENCE { cA TRUE, pathLenConstraint 0 }
//! let bc = BasicConstraints::from_der(&[0x30, 0x06, 0x01, 0x01, 0xff, 0x02, 0x01, 0x00])?;
//! assert!(bc.is_ca());
//! assert_eq!(bc.path_len_constraint(), Some(0));
//!
//! // KeyUsage ::= BIT STRING { keyCertSign, cRLSign }
//! let ku = KeyUsage::from_der(&[0x03, 0x02, 0x01, 0x06])?;
//! assert!(ku.key_cert_sign() && ku.is_set(KeyUsage::CRL_SIGN));
//! assert!(!ku.digital_signature());
//!
//! // ExtKeyUsageSyntax ::= SEQUENCE { id-kp-serverAuth }
//! let mut der = vec![0x30, 0x0a, 0x06, 0x08];
//! der.extend_from_slice(oid::KP_SERVER_AUTH);
//! let eku = ExtendedKeyUsage::from_der(&der)?;
//! assert!(eku.server_auth());
//! assert_eq!(eku.purposes().collect::<Vec<_>>(), [oid::KP_SERVER_AUTH]);
//! # Ok::<(), torajs_x509::Error>(())
//! ```

use crate::der::{Reader, Tag};
use crate::{Error, oid};

/// The basic constraints extension (RFC 5280 §4.2.1.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BasicConstraints {
    ca: bool,
    path_len_constraint: Option<u64>,
}

impl BasicConstraints {
    /// Decodes `BasicConstraints ::= SEQUENCE { cA BOOLEAN DEFAULT FALSE,
    /// pathLenConstraint INTEGER (0..MAX) OPTIONAL }`.
    ///
    /// An explicitly encoded `cA FALSE` is accepted, although DER omits
    /// default values, because certificates in use carry it. A
    /// `pathLenConstraint` without `cA` is accepted and kept; whether it
    /// matters is up to path validation.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for malformed DER, a negative path length, or one
    /// of 2^64 or more; [`Error::TrailingData`] for bytes after the
    /// sequence.
    pub fn from_der(der: &[u8]) -> Result<Self, Error> {
        Reader::read_all(der, |r| {
            r.read_sequence(|r| {
                let ca = if r.peek(Tag::BOOLEAN) {
                    r.read_bool()?
                } else {
                    false
                };
                let path_len_constraint = if r.is_empty() {
                    None
                } else {
                    Some(r.read_u64()?)
                };
                Ok(BasicConstraints {
                    ca,
                    path_len_constraint,
                })
            })
        })
    }

    /// Whether the subject is a certification authority (`cA`).
    #[must_use]
    pub const fn is_ca(&self) -> bool {
        self.ca
    }

    /// The most intermediate certificates that may follow this one in a
    /// path (`pathLenConstraint`), `None` for no limit.
    #[must_use]
    pub const fn path_len_constraint(&self) -> Option<u64> {
        self.path_len_constraint
    }
}

/// The key usage extension (RFC 5280 §4.2.1.3): a set of the nine named
/// bits, `digitalSignature` (0) to `decipherOnly` (8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyUsage(u16);

impl KeyUsage {
    /// Bit 0, `digitalSignature`.
    pub const DIGITAL_SIGNATURE: u8 = 0;
    /// Bit 1, `nonRepudiation` (`contentCommitment`).
    pub const NON_REPUDIATION: u8 = 1;
    /// Bit 2, `keyEncipherment`.
    pub const KEY_ENCIPHERMENT: u8 = 2;
    /// Bit 3, `dataEncipherment`.
    pub const DATA_ENCIPHERMENT: u8 = 3;
    /// Bit 4, `keyAgreement`.
    pub const KEY_AGREEMENT: u8 = 4;
    /// Bit 5, `keyCertSign`.
    pub const KEY_CERT_SIGN: u8 = 5;
    /// Bit 6, `cRLSign`.
    pub const CRL_SIGN: u8 = 6;
    /// Bit 7, `encipherOnly`.
    pub const ENCIPHER_ONLY: u8 = 7;
    /// Bit 8, `decipherOnly`.
    pub const DECIPHER_ONLY: u8 = 8;

    /// Decodes `KeyUsage ::= BIT STRING`.
    ///
    /// Bits past `decipherOnly` are ignored, a string with no bit set is
    /// accepted, and so are trailing zero bits, which DER would remove
    /// (X.690 §11.2.2), as in webpki.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for a malformed `BIT STRING` (see
    /// [`Reader::read_bit_string`]); [`Error::TrailingData`] for bytes
    /// after it.
    pub fn from_der(der: &[u8]) -> Result<Self, Error> {
        let bits = Reader::read_all(der, Reader::read_bit_string)?;
        let byte = |i: usize| u16::from(bits.bytes().get(i).copied().unwrap_or(0).reverse_bits());
        Ok(KeyUsage(byte(0) | ((byte(1) & 1) << 8)))
    }

    /// Whether named bit `bit` is set; always false from 9 up.
    #[must_use]
    pub const fn is_set(&self, bit: u8) -> bool {
        bit < 9 && self.0 & (1 << bit) != 0
    }

    /// Whether `digitalSignature` is set.
    #[must_use]
    pub const fn digital_signature(&self) -> bool {
        self.is_set(Self::DIGITAL_SIGNATURE)
    }

    /// Whether `keyCertSign` is set.
    #[must_use]
    pub const fn key_cert_sign(&self) -> bool {
        self.is_set(Self::KEY_CERT_SIGN)
    }
}

/// The extended key usage extension (RFC 5280 §4.2.1.12): a non-empty
/// sequence of key purpose identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExtendedKeyUsage<'a> {
    purposes: &'a [u8],
}

impl<'a> ExtendedKeyUsage<'a> {
    /// Decodes `ExtKeyUsageSyntax ::= SEQUENCE SIZE (1..MAX) OF
    /// KeyPurposeId`, checking that every element is an `OBJECT
    /// IDENTIFIER`.
    ///
    /// # Errors
    ///
    /// [`Error::EmptyEkuExtension`] for an empty sequence,
    /// [`Error::BadDer`] for malformed DER, [`Error::TrailingData`] for
    /// bytes after the sequence.
    pub fn from_der(der: &'a [u8]) -> Result<Self, Error> {
        let purposes = Reader::read_all(der, |r| r.read(Tag::SEQUENCE))?;
        if purposes.is_empty() {
            return Err(Error::EmptyEkuExtension);
        }
        Reader::read_all(purposes, |r| {
            while !r.is_empty() {
                r.read_oid()?;
            }
            Ok(())
        })?;
        Ok(ExtendedKeyUsage { purposes })
    }

    /// The key purpose identifiers, as encoded `OBJECT IDENTIFIER`
    /// contents, in certificate order.
    #[must_use]
    pub fn purposes(&self) -> Purposes<'a> {
        Purposes(Reader::new(self.purposes))
    }

    /// Whether `purpose` (encoded contents, as in [`oid`]) is listed.
    #[must_use]
    pub fn contains(&self, purpose: &[u8]) -> bool {
        self.purposes().any(|p| p == purpose)
    }

    /// Whether `id-kp-serverAuth` is listed. `anyExtendedKeyUsage` does
    /// not count, as in rustls/webpki and BoringSSL.
    #[must_use]
    pub fn server_auth(&self) -> bool {
        self.contains(oid::KP_SERVER_AUTH)
    }
}

/// Iterator over the key purposes of an [`ExtendedKeyUsage`].
#[derive(Clone, Debug)]
pub struct Purposes<'a>(Reader<'a>);

impl core::iter::FusedIterator for Purposes<'_> {}

impl<'a> Iterator for Purposes<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        // the sequence was checked to hold only well-formed identifiers
        self.0.read_oid().ok()
    }
}

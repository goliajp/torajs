//! Certificates (RFC 5280 §4.1), parsed in place.

use crate::der::{Reader, Tag};
use crate::{Error, UnixTime, oid};

/// An X.509 v3 certificate, as sub-slices of its DER encoding.
///
/// Parsing checks the structure and the rules that do not depend on the
/// rest of a path; signatures, validity periods, constraints and names
/// are checked by path validation. The value is a fixed set of borrowed
/// slices: it lives on the stack and never allocates.
///
/// Extension values are kept as the DER encoding of the extension's own
/// type (the contents of `extnValue`); [`ext`](crate::ext) decodes them.
///
/// ```
/// use torajs_x509::ext::BasicConstraints;
/// use torajs_x509::{Cert, Error, UnixTime};
///
/// fn is_ca_valid_at(der: &[u8], now: UnixTime) -> Result<bool, Error> {
///     let cert = Cert::parse(der)?;
///     let ca = match cert.basic_constraints() {
///         Some(bc) => BasicConstraints::from_der(bc)?.is_ca(),
///         None => false,
///     };
///     Ok(ca && cert.not_before() <= now && now <= cert.not_after())
/// }
///
/// assert_eq!(is_ca_valid_at(&[0x30, 0x00], UnixTime::from_secs(0)), Err(Error::BadDer));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cert<'a> {
    der: &'a [u8],
    tbs: &'a [u8],
    serial: &'a [u8],
    signature_algorithm: &'a [u8],
    issuer: &'a [u8],
    validity: (UnixTime, UnixTime),
    subject: &'a [u8],
    spki: &'a [u8],
    signature: &'a [u8],
    key_usage: Option<&'a [u8]>,
    subject_alt_name: Option<&'a [u8]>,
    basic_constraints: Option<&'a [u8]>,
    name_constraints: Option<&'a [u8]>,
    extended_key_usage: Option<&'a [u8]>,
    extended_key_usage_critical: bool,
}

impl<'a> Cert<'a> {
    /// Parses a DER `Certificate`, which must fill `der`.
    ///
    /// - Only version 3 is accepted.
    /// - The serial number is kept as encoded; its sign and length are not
    ///   checked, since certificates in use break both rules of RFC 5280
    ///   §4.1.2.2.
    /// - The `signature` field of `tbsCertificate` must equal the outer
    ///   `signatureAlgorithm` byte for byte.
    /// - Validity times may be `UTCTime` or `GeneralizedTime` for any date.
    /// - `issuerUniqueID` and `subjectUniqueID` are skipped.
    /// - An empty extension list is accepted: RFC 5280 §4.1 forbids it to
    ///   issuers, but Go and OpenSSL have issued such certificates and Go
    ///   and webpki accept them.
    /// - `critical` written out as `FALSE` is accepted, as in Go and
    ///   webpki, although DER omits a value equal to its default (X.690
    ///   §11.5); any `BOOLEAN` other than `00` or `FF` is malformed.
    /// - Key usage, subject alternative name, basic constraints, name
    ///   constraints and extended key usage are kept. Any other extension
    ///   is ignored when non-critical and refused when critical.
    /// - An extension whose identifier is under `id-ce` (2.5.29) or
    ///   `id-pe` (1.3.6.1.5.5.7.1) with a last arc below 128, which covers
    ///   every standard certificate extension, may appear only once. Other
    ///   extensions, which are ignored, are not compared with each other,
    ///   so that parsing stays linear in the size of the certificate.
    ///
    /// # Errors
    ///
    /// - [`Error::BadDer`], [`Error::BadDerTime`] or
    ///   [`Error::TrailingData`] for malformed DER, at any level.
    /// - [`Error::UnsupportedCertVersion`] for any version other than 3.
    /// - [`Error::SignatureAlgorithmMismatch`] when the two signature
    ///   algorithms differ.
    /// - [`Error::MalformedExtensions`] for a repeated extension.
    /// - [`Error::CriticalAuthorityKeyIdentifier`] or
    ///   [`Error::CriticalSubjectKeyIdentifier`] for a key identifier
    ///   extension marked critical, which RFC 5280 §4.2.1.1 and §4.2.1.2
    ///   forbid.
    /// - [`Error::UnsupportedCriticalExtension`] for any other critical
    ///   extension the crate does not process.
    pub fn parse(der: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with(der, false)
    }

    // a trust anchor's critical extensions are not processed (RFC 5280
    // §6.1.1 (d) takes only its name, key and, optionally, constraints)
    pub(crate) fn parse_with(der: &'a [u8], ignore_critical: bool) -> Result<Self, Error> {
        let (tbs_value, tbs, outer_alg, signature) = Reader::read_all(der, |r| {
            r.read_sequence(|r| {
                let (tbs_value, tbs) = r.read_encoded(Tag::SEQUENCE)?;
                let (_, alg) = r.read_encoded(Tag::SEQUENCE)?;
                Ok((tbs_value, tbs, alg, r.read_bit_string_bytes()?))
            })
        })?;
        Reader::read_all(tbs_value, |r| {
            match r.read_optional_explicit(0, Reader::read_u64)? {
                Some(2) => {}
                _ => return Err(Error::UnsupportedCertVersion),
            }
            let serial = r.read(Tag::INTEGER)?;
            if serial.is_empty() {
                return Err(Error::BadDer);
            }
            let (_, signature_algorithm) = r.read_encoded(Tag::SEQUENCE)?;
            if signature_algorithm != outer_alg {
                return Err(Error::SignatureAlgorithmMismatch);
            }
            let (_, issuer) = r.read_encoded(Tag::SEQUENCE)?;
            let validity = r.read_sequence(|r| Ok((r.read_time()?, r.read_time()?)))?;
            let (_, subject) = r.read_encoded(Tag::SEQUENCE)?;
            let (_, spki) = r.read_encoded(Tag::SEQUENCE)?;
            r.read_optional(Tag::context_primitive(1))?;
            r.read_optional(Tag::context_primitive(2))?;
            let mut cert = Cert {
                der,
                tbs,
                serial,
                signature_algorithm,
                issuer,
                validity,
                subject,
                spki,
                signature,
                key_usage: None,
                subject_alt_name: None,
                basic_constraints: None,
                name_constraints: None,
                extended_key_usage: None,
                extended_key_usage_critical: false,
            };
            r.read_optional_explicit(3, |r| {
                r.read_sequence(|r| cert.read_extensions(r, ignore_critical))
            })?;
            Ok(cert)
        })
    }

    fn read_extensions(&mut self, r: &mut Reader<'a>, ignore_critical: bool) -> Result<(), Error> {
        let mut seen = [0u128; 2];
        while !r.is_empty() {
            let (id, critical, value) = r.read_sequence(|r| {
                let id = r.read_oid()?;
                let critical = r.peek(Tag::BOOLEAN) && r.read_bool()?;
                Ok((id, critical, r.read_octet_string()?))
            })?;
            if let Some((set, bit)) = dedup_slot(id) {
                if seen[set] & bit != 0 {
                    return Err(Error::MalformedExtensions);
                }
                seen[set] |= bit;
            }
            let slot = match id {
                oid::KEY_USAGE => &mut self.key_usage,
                oid::SUBJECT_ALT_NAME => &mut self.subject_alt_name,
                oid::BASIC_CONSTRAINTS => &mut self.basic_constraints,
                oid::NAME_CONSTRAINTS => &mut self.name_constraints,
                oid::EXTENDED_KEY_USAGE => {
                    self.extended_key_usage_critical = critical;
                    &mut self.extended_key_usage
                }
                oid::AUTHORITY_KEY_IDENTIFIER if critical && !ignore_critical => {
                    return Err(Error::CriticalAuthorityKeyIdentifier);
                }
                oid::SUBJECT_KEY_IDENTIFIER if critical && !ignore_critical => {
                    return Err(Error::CriticalSubjectKeyIdentifier);
                }
                _ if critical && !ignore_critical => {
                    return Err(Error::UnsupportedCriticalExtension);
                }
                _ => continue,
            };
            *slot = Some(value);
        }
        Ok(())
    }

    /// The whole DER encoding of the certificate: the input of
    /// [`parse`](Self::parse), for a caller that keeps a copy of it
    /// beyond the borrow.
    #[must_use]
    pub const fn der(&self) -> &'a [u8] {
        self.der
    }

    /// The whole DER encoding of `tbsCertificate`: the bytes the
    /// signature covers.
    #[must_use]
    pub const fn tbs(&self) -> &'a [u8] {
        self.tbs
    }

    /// The contents of the `serialNumber` `INTEGER`, exactly as encoded
    /// (two's complement, possibly with a leading zero byte).
    #[must_use]
    pub const fn serial(&self) -> &'a [u8] {
        self.serial
    }

    /// The whole DER encoding of the signature `AlgorithmIdentifier`, as
    /// [`verify_signature`](crate::verify_signature) takes it.
    #[must_use]
    pub const fn signature_algorithm(&self) -> &'a [u8] {
        self.signature_algorithm
    }

    /// The whole DER encoding of the issuer `Name`.
    #[must_use]
    pub const fn issuer(&self) -> &'a [u8] {
        self.issuer
    }

    /// The start of the validity period, `notBefore`.
    #[must_use]
    pub const fn not_before(&self) -> UnixTime {
        self.validity.0
    }

    /// The end of the validity period, `notAfter`.
    #[must_use]
    pub const fn not_after(&self) -> UnixTime {
        self.validity.1
    }

    /// The whole DER encoding of the subject `Name`.
    #[must_use]
    pub const fn subject(&self) -> &'a [u8] {
        self.subject
    }

    /// The whole DER encoding of `subjectPublicKeyInfo`, as
    /// [`verify_signature`](crate::verify_signature) takes it.
    #[must_use]
    pub const fn spki(&self) -> &'a [u8] {
        self.spki
    }

    /// The signature value, the contents of `signatureValue`.
    #[must_use]
    pub const fn signature(&self) -> &'a [u8] {
        self.signature
    }

    /// The key usage extension value, for
    /// [`KeyUsage::from_der`](crate::ext::KeyUsage::from_der).
    #[must_use]
    pub const fn key_usage(&self) -> Option<&'a [u8]> {
        self.key_usage
    }

    /// The subject alternative name extension value (`GeneralNames`).
    #[must_use]
    pub const fn subject_alt_name(&self) -> Option<&'a [u8]> {
        self.subject_alt_name
    }

    /// The basic constraints extension value, for
    /// [`BasicConstraints::from_der`](crate::ext::BasicConstraints::from_der).
    #[must_use]
    pub const fn basic_constraints(&self) -> Option<&'a [u8]> {
        self.basic_constraints
    }

    /// The name constraints extension value (`NameConstraints`).
    #[must_use]
    pub const fn name_constraints(&self) -> Option<&'a [u8]> {
        self.name_constraints
    }

    /// The extended key usage extension value, for
    /// [`ExtendedKeyUsage::from_der`](crate::ext::ExtendedKeyUsage::from_der).
    #[must_use]
    pub const fn extended_key_usage(&self) -> Option<&'a [u8]> {
        self.extended_key_usage
    }

    // whether the extended key usage extension, if any, is marked critical
    pub(crate) const fn extended_key_usage_critical(&self) -> bool {
        self.extended_key_usage_critical
    }
}

// every standard certificate extension sits under id-ce (2.5.29) or
// id-pe (1.3.6.1.5.5.7.1) with a single-byte last arc, which is below 128,
// so one bit each catches repeats in constant space and time
fn dedup_slot(id: &[u8]) -> Option<(usize, u128)> {
    match *id {
        [0x55, 0x1d, n] if n < 128 => Some((0, 1 << n)),
        [0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, n] if n < 128 => Some((1, 1 << n)),
        _ => None,
    }
}

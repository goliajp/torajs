//! `CertificateVerify` (§4.4.3): what a signature covers, for either
//! signer, and the check of the peer's.

use super::certificate::{KeyKind, PeerKey};
use super::message_body;
use crate::codec::Reader;
use crate::error::Error;
use crate::key_schedule::MAX_HASH_LEN;
use crate::registry::SignatureScheme;

/// `certificate_verify` (§4).
pub(crate) const CERTIFICATE_VERIFY: u8 = 15;

/// Which side signs a `CertificateVerify`; the side picks the context
/// string, so that a signature made by one cannot stand for the other
/// (§4.4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Signer {
    Server,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "read once the server asks for a client certificate"
        )
    )]
    Client,
}

/// 64 spaces, the context string, and a zero byte.
const PREFIX_LEN: usize = 64 + 33 + 1;

const SERVER_PREFIX: [u8; PREFIX_LEN] = prefix(b"TLS 1.3, server CertificateVerify");
const CLIENT_PREFIX: [u8; PREFIX_LEN] = prefix(b"TLS 1.3, client CertificateVerify");

const fn prefix(context: &[u8; 33]) -> [u8; PREFIX_LEN] {
    let mut prefix = [b' '; PREFIX_LEN];
    let mut i = 0;
    while i < context.len() {
        prefix[64 + i] = context[i];
        i += 1;
    }
    prefix[PREFIX_LEN - 1] = 0;
    prefix
}

impl Signer {
    /// What the signature covers before the transcript hash.
    pub(crate) const fn prefix(self) -> &'static [u8; PREFIX_LEN] {
        match self {
            Signer::Server => &SERVER_PREFIX,
            Signer::Client => &CLIENT_PREFIX,
        }
    }
}

/// The content a `CertificateVerify` signature covers (§4.4.3): the
/// signer's prefix and the transcript hash.
pub(crate) struct SignedContent {
    bytes: [u8; PREFIX_LEN + MAX_HASH_LEN],
    len: usize,
}

impl SignedContent {
    /// `transcript_hash` is the hash of the messages up to and including
    /// the signer's `Certificate`.
    pub(crate) fn new(signer: Signer, transcript_hash: &[u8]) -> Self {
        let mut bytes = [0u8; PREFIX_LEN + MAX_HASH_LEN];
        let len = PREFIX_LEN + transcript_hash.len();
        bytes[..PREFIX_LEN].copy_from_slice(signer.prefix());
        bytes[PREFIX_LEN..len].copy_from_slice(transcript_hash);
        SignedContent { bytes, len }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// `ecdsa-with-SHA256` (RFC 5758 §3.2), parameters absent.
const ECDSA_SHA256: &[u8] = &[
    0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02,
];
/// `ecdsa-with-SHA384`.
const ECDSA_SHA384: &[u8] = &[
    0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03,
];

/// `id-RSASSA-PSS` with `RSASSA-PSS-params` for one hash (RFC 4055 §3.1):
/// the hash, MGF1 over the same hash, and a salt as long as the hash, as
/// `rsa_pss_rsae_*` signs (§4.2.3). `H` is the last byte of the hash's
/// OID and `S` the salt length; the NULL hash parameters follow RFC 4055
/// §2.1.
macro_rules! pss {
    ($h:literal, $s:literal) => {
        &[
            0x30, 0x41, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a, 0x30,
            0x34, 0xa0, 0x0f, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04,
            0x02, $h, 0x05, 0x00, 0xa1, 0x1c, 0x30, 0x1a, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7,
            0x0d, 0x01, 0x01, 0x08, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03,
            0x04, 0x02, $h, 0x05, 0x00, 0xa2, 0x03, 0x02, 0x01, $s,
        ]
    };
}
const PSS_SHA256: &[u8] = pss!(0x01, 0x20);
const PSS_SHA384: &[u8] = pss!(0x02, 0x30);
const PSS_SHA512: &[u8] = pss!(0x03, 0x40);

/// Reads the peer's `CertificateVerify` (header included) and checks its
/// signature, made as `signer`, over `transcript_hash`, the hash of the
/// messages up to and including the peer's `Certificate`.
///
/// The scheme must be one of `allowed` (the schemes the reader offered or
/// requested) and one §4.4.3 allows (no PKCS #1 v1.5), and must fit the
/// key (§4.2.3: an ECDSA scheme names its curve, an `rsa_pss_rsae_*`
/// scheme takes an `rsaEncryption` key); otherwise `illegal_parameter`.
/// A signature that does not verify is a `decrypt_error`. Gives the
/// scheme of a signature that verifies.
pub(crate) fn verify(
    message: &[u8],
    signer: Signer,
    allowed: &[SignatureScheme],
    key: &PeerKey,
    transcript_hash: &[u8],
) -> Result<SignatureScheme, Error> {
    let body = message_body(message, CERTIFICATE_VERIFY)?;
    let mut r = Reader::new(body);
    let code = r.read_u16()?;
    let signature = r.read_u16_prefixed()?;
    r.finish()?;

    let scheme = SignatureScheme::from_code(code)
        .filter(|s| allowed.contains(s))
        .ok_or(Error::IllegalParameter)?;
    let algorithm = algorithm(scheme, key.kind).ok_or(Error::IllegalParameter)?;

    let signed = SignedContent::new(signer, transcript_hash);
    torajs_x509::verify_signature(algorithm, key.spki(), signed.as_bytes(), signature)
        .map_err(|_| Error::BadSignature)?;
    Ok(scheme)
}

/// The DER `AlgorithmIdentifier` that verifies `scheme` with a key of
/// `kind`, `None` when the pair is not allowed in `CertificateVerify`.
fn algorithm(scheme: SignatureScheme, kind: KeyKind) -> Option<&'static [u8]> {
    Some(match (scheme, kind) {
        (SignatureScheme::EcdsaSecp256r1Sha256, KeyKind::P256) => ECDSA_SHA256,
        (SignatureScheme::EcdsaSecp384r1Sha384, KeyKind::P384) => ECDSA_SHA384,
        (SignatureScheme::RsaPssRsaeSha256, KeyKind::Rsa) => PSS_SHA256,
        (SignatureScheme::RsaPssRsaeSha384, KeyKind::Rsa) => PSS_SHA384,
        (SignatureScheme::RsaPssRsaeSha512, KeyKind::Rsa) => PSS_SHA512,
        // the rsa_pkcs1_* schemes are for certificates only (§4.4.3)
        _ => return None,
    })
}

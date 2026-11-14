//! The server's `CertificateVerify` (§4.4.3).

use super::ClientConfig;
use super::certificate::{KeyKind, PeerKey, message_body};
use crate::codec::Reader;
use crate::error::Error;
use crate::key_schedule::MAX_HASH_LEN;
use crate::registry::SignatureScheme;

/// `certificate_verify` (§4).
pub(crate) const CERTIFICATE_VERIFY: u8 = 15;

/// What a server's signature covers before the transcript hash (§4.4.3):
/// 64 spaces, the context string, and a zero byte.
pub(crate) const PREFIX: [u8; 98] = {
    const CONTEXT: &[u8; 33] = b"TLS 1.3, server CertificateVerify";
    let mut prefix = [b' '; 98];
    let mut i = 0;
    while i < CONTEXT.len() {
        prefix[64 + i] = CONTEXT[i];
        i += 1;
    }
    prefix[97] = 0;
    prefix
};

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

/// Reads a `CertificateVerify` (header included) and checks its signature
/// over `transcript_hash`, the hash of the messages up to and including
/// the server's `Certificate`.
///
/// The scheme must be one the client offered and one §4.4.3 allows (no
/// PKCS #1 v1.5; SHA-1 and the other schemes this crate does not know are
/// never offered), and must fit the key (§4.2.3: an ECDSA scheme names
/// its curve, an `rsa_pss_rsae_*` scheme takes an `rsaEncryption` key);
/// otherwise `illegal_parameter`. A signature that does not verify is a
/// `decrypt_error`. Gives the scheme of a signature that verifies.
pub(super) fn verify(
    message: &[u8],
    config: &ClientConfig<'_>,
    key: &PeerKey,
    transcript_hash: &[u8],
) -> Result<SignatureScheme, Error> {
    let body = message_body(message, CERTIFICATE_VERIFY)?;
    let mut r = Reader::new(body);
    let code = r.read_u16()?;
    let signature = r.read_u16_prefixed()?;
    r.finish()?;

    let scheme = SignatureScheme::from_code(code)
        .filter(|s| config.signature_schemes().contains(s))
        .ok_or(Error::IllegalParameter)?;
    let algorithm = algorithm(scheme, key.kind).ok_or(Error::IllegalParameter)?;

    let mut signed = [0u8; PREFIX.len() + MAX_HASH_LEN];
    let signed_len = PREFIX.len() + transcript_hash.len();
    signed[..PREFIX.len()].copy_from_slice(&PREFIX);
    signed[PREFIX.len()..signed_len].copy_from_slice(transcript_hash);
    torajs_x509::verify_signature(algorithm, key.spki(), &signed[..signed_len], signature)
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

#[cfg(test)]
mod tests;

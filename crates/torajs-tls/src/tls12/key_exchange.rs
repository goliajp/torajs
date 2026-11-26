//! The server's TLS 1.2 `ServerKeyExchange` for ECDHE (RFC 8422 §5.4):
//! its curve and public key, and the signature over them.

use torajs_crypto::{p256, p384, x25519};

use crate::client::RANDOM_LEN;
use crate::codec::{Reader, Writer};
use crate::conn::cert_verify::{ECDSA_SHA256, ECDSA_SHA384, PSS_SHA256, PSS_SHA384, PSS_SHA512};
use crate::conn::certificate::{KeyKind, PeerKey};
use crate::conn::message_body;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

/// `server_key_exchange` (RFC 5246 §7.4).
pub(crate) const SERVER_KEY_EXCHANGE: u8 = 12;

/// `named_curve` (RFC 8422 §5.4), the only `ECCurveType` allowed.
const NAMED_CURVE: u8 = 3;

/// `sha256WithRSAEncryption` (RFC 4055 §5), NULL parameters.
const RSA_PKCS1_SHA256: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b, 0x05, 0x00,
];
/// `sha384WithRSAEncryption`.
const RSA_PKCS1_SHA384: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c, 0x05, 0x00,
];
/// `sha512WithRSAEncryption`.
const RSA_PKCS1_SHA512: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d, 0x05, 0x00,
];

/// The longest content the signature covers: both randoms, then
/// `ServerECDHParams` with an uncompressed P-384 point (1 + 2 + 1 + 97).
const MAX_SIGNED_LEN: usize = 2 * RANDOM_LEN + 4 + p384::UNCOMPRESSED_LEN;

/// What a verified `ServerKeyExchange` gives.
#[derive(Debug)]
pub(crate) struct ServerParams<'m> {
    pub(crate) group: NamedGroup,
    pub(crate) public: &'m [u8],
    pub(crate) scheme: SignatureScheme,
}

/// What the client offered and drew, that a `ServerKeyExchange` is
/// checked against.
pub(crate) struct KxCheck<'a> {
    pub(crate) groups: &'a [NamedGroup],
    pub(crate) schemes: &'a [SignatureScheme],
    pub(crate) client_random: &'a [u8; RANDOM_LEN],
    pub(crate) server_random: &'a [u8; RANDOM_LEN],
}

/// Reads a `ServerKeyExchange` (header included) and verifies its
/// signature with the end-entity key, before anything in it is used.
///
/// The curve type must be `named_curve`, the curve one the client
/// offered, the public key of the curve's length and form (32 bytes for
/// X25519, an uncompressed point for P-256 and P-384), and the scheme one
/// the client offered (RFC 5246 §7.4.3) that fits the key; otherwise
/// `illegal_parameter`. A signature that does not verify is a
/// `decrypt_error`.
pub(crate) fn read<'m>(
    message: &'m [u8],
    check: &KxCheck<'_>,
    key: &PeerKey,
) -> Result<ServerParams<'m>, Error> {
    let body = message_body(message, SERVER_KEY_EXCHANGE)?;
    let mut r = Reader::new(body);
    let curve_type = r.read_u8()?;
    let code = r.read_u16()?;
    let public = r.read_u8_prefixed()?;
    let params_len = body.len().saturating_sub(r.remaining());
    let scheme_code = r.read_u16()?;
    let signature = r.read_u16_prefixed()?;
    r.finish()?;
    if public.is_empty() {
        return Err(Error::DecodeError);
    }
    if curve_type != NAMED_CURVE {
        return Err(Error::IllegalParameter);
    }
    let group = NamedGroup::from_code(code)
        .filter(|g| check.groups.contains(g))
        .ok_or(Error::IllegalParameter)?;
    check_public(group, public)?;
    let scheme = SignatureScheme::from_code(scheme_code)
        .filter(|s| check.schemes.contains(s))
        .ok_or(Error::IllegalParameter)?;
    let algorithm = algorithm(scheme, key.kind).ok_or(Error::IllegalParameter)?;

    let params = body.get(..params_len).ok_or(Error::DecodeError)?;
    let mut signed = [0u8; MAX_SIGNED_LEN];
    let len = {
        let mut w = Writer::new(&mut signed);
        w.put_bytes(check.client_random)?;
        w.put_bytes(check.server_random)?;
        w.put_bytes(params)?;
        w.len()
    };
    let content = signed.get(..len).ok_or(Error::DecodeError)?;
    torajs_x509::verify_signature(algorithm, key.spki(), content, signature)
        .map_err(|_| Error::BadSignature)?;
    Ok(ServerParams {
        group,
        public,
        scheme,
    })
}

/// The length and form of a public key on `group` (RFC 8422 §5.4,
/// RFC 7748 §6.1); whether it is a point of the curve, or of low order
/// for X25519, is found when the shared secret is computed.
fn check_public(group: NamedGroup, public: &[u8]) -> Result<(), Error> {
    let fits = match group {
        NamedGroup::X25519 => public.len() == x25519::KEY_LEN,
        NamedGroup::Secp256r1 => {
            public.len() == p256::UNCOMPRESSED_LEN && public.first() == Some(&4)
        }
        NamedGroup::Secp384r1 => {
            public.len() == p384::UNCOMPRESSED_LEN && public.first() == Some(&4)
        }
    };
    if fits {
        Ok(())
    } else {
        Err(Error::IllegalParameter)
    }
}

/// The DER `AlgorithmIdentifier` that verifies `scheme` with a key of
/// `kind` in TLS 1.2: every scheme a client can offer has one, so a
/// server may use any of them (RFC 5246 §7.4.3). An ECDSA scheme names a
/// hash only, not a curve, in TLS 1.2 (RFC 8446 §4.2.3).
pub(crate) fn algorithm(scheme: SignatureScheme, kind: KeyKind) -> Option<&'static [u8]> {
    let ec = matches!(kind, KeyKind::P256 | KeyKind::P384);
    let rsa = kind == KeyKind::Rsa;
    Some(match scheme {
        SignatureScheme::EcdsaSecp256r1Sha256 if ec => ECDSA_SHA256,
        SignatureScheme::EcdsaSecp384r1Sha384 if ec => ECDSA_SHA384,
        SignatureScheme::RsaPssRsaeSha256 if rsa => PSS_SHA256,
        SignatureScheme::RsaPssRsaeSha384 if rsa => PSS_SHA384,
        SignatureScheme::RsaPssRsaeSha512 if rsa => PSS_SHA512,
        SignatureScheme::RsaPkcs1Sha256 if rsa => RSA_PKCS1_SHA256,
        SignatureScheme::RsaPkcs1Sha384 if rsa => RSA_PKCS1_SHA384,
        SignatureScheme::RsaPkcs1Sha512 if rsa => RSA_PKCS1_SHA512,
        _ => return None,
    })
}

#[cfg(test)]
mod tests;

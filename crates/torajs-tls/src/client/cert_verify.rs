//! The server's `CertificateVerify` (§4.4.3).

use super::ClientConfig;
use crate::conn::cert_verify::{self as peer, Signer};
use crate::conn::certificate::PeerKey;
use crate::error::Error;
use crate::registry::SignatureScheme;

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
    peer::verify(
        message,
        Signer::Server,
        config.signature_schemes(),
        key,
        transcript_hash,
    )
}

#[cfg(test)]
mod tests;

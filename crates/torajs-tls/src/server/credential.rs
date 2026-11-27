//! [`Credential`], one certificate chain a server or a client can
//! authenticate with.

use core::fmt;

use torajs_x509::Cert;
use torajs_x509::ext::KeyUsage;

use super::SigningKey;
use super::config::nonempty_and_distinct;
use crate::error::Error;
use crate::registry::SignatureScheme;

/// Longest `certificate_list` of a `Certificate` message: its three-byte
/// length prefix (§4.4.2).
const MAX_CERTIFICATE_LIST: usize = (1 << 24) - 1;

/// One way a server or a client can authenticate: a certificate chain,
/// the key of its end-entity certificate, and the schemes it signs with
/// in the order it prefers them, [`SignatureScheme::DEFAULT`] unless set.
///
/// A client takes one in
/// [`ClientHello::with_credential`](crate::client::ClientHello::with_credential)
/// and signs with its first scheme that the key signs with and the
/// server's `CertificateRequest` lists.
///
/// A [`ServerConfig`](super::ServerConfig) holds one credential or more;
/// for each client it signs with the first scheme of a credential's list
/// that the credential's key signs with ([`SigningKey::schemes`]) and the
/// client lists in `signature_algorithms`.
///
/// `Debug` prints the chain's length, the key's kind and the schemes.
///
/// ```
/// use torajs_tls::server::{Credential, SigningKey};
/// use torajs_tls::{Error, SignatureScheme};
///
/// /// An RSA credential that signs with SHA-384 when the client accepts
/// /// it, and with SHA-256 otherwise.
/// fn sha384_first<'a>(
///     chain: &'a [&'a [u8]],
///     key: &'a SigningKey,
/// ) -> Result<Credential<'a>, Error> {
///     Credential::new(chain, key)?.with_signing_schemes(&[
///         SignatureScheme::RsaPssRsaeSha384,
///         SignatureScheme::RsaPssRsaeSha256,
///     ])
/// }
/// ```
#[derive(Clone, Copy)]
pub struct Credential<'a> {
    chain: &'a [&'a [u8]],
    key: &'a SigningKey,
    signing_schemes: &'a [SignatureScheme],
}

impl fmt::Debug for Credential<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credential")
            .field("certificates", &self.chain.len())
            .field("key", self.key)
            .field("signing_schemes", &self.signing_schemes)
            .finish()
    }
}

impl<'a> Credential<'a> {
    /// A credential that sends `chain`, DER certificates with the
    /// end-entity certificate first, and signs with `key`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when the chain is empty, holds an empty
    /// certificate or is longer than a `Certificate` message holds, or
    /// when its end-entity certificate does not parse, carries another
    /// key than `key`, or has a key usage extension that does not allow
    /// `digitalSignature`, which a `CertificateVerify` needs (§4.4.2.2).
    pub fn new(chain: &'a [&'a [u8]], key: &'a SigningKey) -> Result<Self, Error> {
        let leaf = chain.first().ok_or(Error::InvalidConfig)?;
        let mut total = 0usize;
        for cert in chain {
            if cert.is_empty() {
                return Err(Error::InvalidConfig);
            }
            // cert_data<1..2^24-1> and an empty extensions<0..2^16-1>
            total = total.saturating_add(3 + cert.len() + 2);
        }
        if total > MAX_CERTIFICATE_LIST {
            return Err(Error::InvalidConfig);
        }
        let leaf = Cert::parse(leaf).map_err(|_| Error::InvalidConfig)?;
        if !key.matches(leaf.spki()) {
            return Err(Error::InvalidConfig);
        }
        if let Some(usage) = leaf.key_usage() {
            let usage = KeyUsage::from_der(usage).map_err(|_| Error::InvalidConfig)?;
            if !usage.digital_signature() {
                return Err(Error::InvalidConfig);
            }
        }
        Ok(Credential {
            chain,
            key,
            signing_schemes: SignatureScheme::DEFAULT,
        })
    }

    /// The schemes this credential signs the server's `CertificateVerify`
    /// with, most preferred first.
    ///
    /// A scheme the key does not sign with may be listed, so that one list
    /// serves RSA and ECDSA keys alike; the `rsa_pkcs1_*` schemes may be
    /// listed too, but never sign a `CertificateVerify` (§4.4.3). A
    /// credential whose list names no scheme of its key is never chosen.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for an empty list or a scheme listed
    /// twice.
    pub fn with_signing_schemes(self, schemes: &'a [SignatureScheme]) -> Result<Self, Error> {
        if !nonempty_and_distinct(schemes) {
            return Err(Error::InvalidConfig);
        }
        Ok(Credential {
            signing_schemes: schemes,
            ..self
        })
    }

    /// The certificate chain, end-entity certificate first.
    #[must_use]
    pub const fn chain(&self) -> &'a [&'a [u8]] {
        self.chain
    }

    /// The key of the end-entity certificate.
    #[must_use]
    pub const fn key(&self) -> &'a SigningKey {
        self.key
    }

    /// The schemes this credential signs with, most preferred first.
    #[must_use]
    pub const fn signing_schemes(&self) -> &'a [SignatureScheme] {
        self.signing_schemes
    }

    /// The first of the signing schemes that the key signs with and
    /// `accepts` takes.
    pub(crate) fn scheme(
        &self,
        accepts: impl Fn(SignatureScheme) -> bool,
    ) -> Option<SignatureScheme> {
        self.signing_schemes
            .iter()
            .copied()
            .find(|&s| self.key.schemes().any(|k| k == s) && accepts(s))
    }
}

//! [`ClientCert`]: what the client answers a `CertificateRequest` with,
//! an empty `Certificate` or its chain and a `CertificateVerify`
//! (§4.4.2, §4.4.3).

use core::mem;

use crate::client::certificate::EMPTY_CERTIFICATE;
use crate::client::credential::ClientAuth;
use crate::codec::Writer;
use crate::conn::cert_verify::{SignedContent, Signer as Side};
use crate::conn::rng::Drbg;
use crate::error::Error;
use crate::key_schedule::{HashAlgorithm, Transcript};
use crate::registry::SignatureScheme;
use crate::server::Credential;
use crate::server::messages;
use crate::server::signing_key::MAX_SIGNATURE_LEN;

/// A `CertificateVerify` without its signature: the message header, the
/// scheme and the signature's length prefix.
const CERTIFICATE_VERIFY_HEAD: usize = 4 + 2 + 2;

/// A credential and the generator of its one signature's randomness,
/// which wipes itself on drop.
pub(super) struct Signer<'c> {
    credential: Credential<'c>,
    rng: Drbg,
}

/// Where the client's own certificate stands in a handshake.
pub(super) enum ClientCert<'c> {
    /// No `CertificateRequest` has come. Holds what a client with a
    /// credential would sign with.
    NotRequested(Option<Signer<'c>>),
    /// A request came and the client has no credential: it sends an
    /// empty `Certificate`.
    Empty,
    /// A request came: the client sends its chain and signs with the
    /// scheme.
    Sign(Signer<'c>, SignatureScheme),
}

impl<'c> ClientCert<'c> {
    /// The state before the server's flight, for a client with `auth` or
    /// without a credential; `hello_hash` is the transcript hash up to
    /// the `ServerHello`.
    pub(super) fn new(auth: Option<&ClientAuth<'c>>, hello_hash: &[u8]) -> Self {
        ClientCert::NotRequested(auth.map(|auth| Signer {
            credential: auth.credential(),
            rng: auth.rng(hello_hash),
        }))
    }

    /// Takes a `CertificateRequest` whose `signature_algorithms` list is
    /// `offered`, two bytes a scheme. A client with a credential signs
    /// with the credential's most preferred scheme in the list; its key
    /// signs with ECDSA or RSASSA-PSS only, so no other scheme is chosen.
    ///
    /// # Errors
    ///
    /// [`Error::HandshakeFailure`] when the list holds none of the
    /// credential's schemes; [`Error::UnexpectedMessage`] for a second
    /// request.
    pub(super) fn request(&mut self, offered: &[u8]) -> Result<(), Error> {
        *self = match mem::replace(self, ClientCert::Empty) {
            ClientCert::NotRequested(None) => ClientCert::Empty,
            ClientCert::NotRequested(Some(signer)) => {
                let scheme = signer
                    .credential
                    .scheme(|s| offered.as_chunks().0.contains(&s.code().to_be_bytes()))
                    .ok_or(Error::HandshakeFailure)?;
                ClientCert::Sign(signer, scheme)
            }
            ClientCert::Empty | ClientCert::Sign(..) => return Err(Error::UnexpectedMessage),
        };
        Ok(())
    }

    /// The scheme of the client's `CertificateVerify`, when it sends one.
    pub(super) const fn scheme(&self) -> Option<SignatureScheme> {
        match self {
            ClientCert::Sign(_, scheme) => Some(*scheme),
            ClientCert::NotRequested(_) | ClientCert::Empty => None,
        }
    }

    /// The most [`write`](Self::write) takes: an ECDSA signature has no
    /// fixed length.
    pub(super) fn max_len(&self) -> usize {
        match self {
            ClientCert::NotRequested(_) => 0,
            ClientCert::Empty => EMPTY_CERTIFICATE.len(),
            ClientCert::Sign(signer, _) => {
                messages::certificate_len(signer.credential.chain())
                    + CERTIFICATE_VERIFY_HEAD
                    + signer.credential.key().max_signature_len()
            }
        }
    }

    /// Writes the client's `Certificate`, and its `CertificateVerify`
    /// over the transcript up to that `Certificate`, and takes them into
    /// `transcript`; nothing when no request came.
    pub(super) fn write<H: HashAlgorithm>(
        &mut self,
        w: &mut Writer<'_>,
        transcript: &mut Transcript<H>,
    ) -> Result<(), Error> {
        let (signer, scheme) = match self {
            ClientCert::NotRequested(_) => return Ok(()),
            ClientCert::Empty => {
                w.put_bytes(&EMPTY_CERTIFICATE)?;
                transcript.update(w.written());
                return Ok(());
            }
            ClientCert::Sign(signer, scheme) => (signer, *scheme),
        };
        messages::certificate(w, signer.credential.chain())?;
        transcript.update(w.written());

        let hash = transcript.hash();
        let signed = SignedContent::new(Side::Client, hash.as_ref());
        let mut signature = [0u8; MAX_SIGNATURE_LEN];
        let key = signer.credential.key();
        let len = key.sign(scheme, signed.as_bytes(), &mut signer.rng, &mut signature)?;
        let start = w.len();
        messages::certificate_verify(w, scheme, &signature[..len])?;
        transcript.update(&w.written()[start..]);
        Ok(())
    }
}

#[cfg(test)]
mod tests;

//! The connection's side of [`ClientAuth`](super::ClientAuth): what it
//! keeps and the steps of the handshake that concern the client's
//! certificate. The types are public so that the sealed trait can name
//! them, and cannot be named outside the crate.
//!
//! The connection's internal functions reach these steps only through
//! `&mut dyn Hook`, and only [`Checked`] reads a certificate, checks a
//! signature or writes a `CertificateRequest`; a program that makes no
//! connection with a [`ClientCheck`] never instantiates [`Checked`], so
//! that code is not in it.

use core::fmt;

use torajs_crypto::Digest;
use torajs_crypto::sha2::{Sha256, Sha384};

use super::{ClientCertVerifier, ClientCheck, NoClientAuth};
use crate::codec::Writer;
use crate::conn::cert_verify::{self, Signer};
use crate::conn::certificate::{self, PeerKey};
use crate::error::Error;
use crate::key_schedule::Transcript;
use crate::registry::SignatureScheme;
use crate::server::messages;

/// Makes what a connection keeps for client authentication.
pub trait Sealed {
    /// What the connection keeps.
    type Keep: Hook;

    /// The value the connection starts with.
    fn keep(self) -> Self::Keep;
}

impl Sealed for NoClientAuth {
    type Keep = NoClientAuth;

    fn keep(self) -> NoClientAuth {
        self
    }
}

impl<'k, V: ClientCertVerifier> Sealed for ClientCheck<'k, V> {
    type Keep = Checked<'k, V>;

    fn keep(self) -> Checked<'k, V> {
        Checked {
            check: self,
            transcript: None,
            stage: Stage::AwaitCert,
        }
    }
}

/// Each step of the handshake that concerns the client's certificate.
pub trait Hook {
    /// The length of the whole `CertificateRequest` message; 0 when the
    /// server asks for no certificate.
    fn request_len(&self) -> usize;

    /// Writes the `CertificateRequest`; called only when
    /// [`request_len`](Self::request_len) is not 0.
    fn write_request(&self, w: &mut Writer<'_>) -> Result<(), Error>;

    /// Takes the transcript once the server's flight is written; called
    /// only when a certificate was requested.
    fn begin(&mut self, transcript: Running);

    /// Reads a message of the client's second flight before its
    /// `Finished`. `Some` when the next message must be the `Finished`,
    /// with the transcript hash it covers.
    fn read(&mut self, message: &[u8]) -> Result<Option<Hash>, Error>;

    /// The client's `Finished` checked out.
    fn finished(&mut self);

    /// The connection failed: drops the transcript and any key kept.
    fn failed(&mut self);

    /// The scheme of the client's `CertificateVerify`, once its
    /// `Finished` checked out.
    fn peer_scheme(&self) -> Option<SignatureScheme>;
}

/// The running transcript, under the hash of the negotiated suite.
pub enum Running {
    /// Under SHA-256.
    Sha256(Transcript<Sha256>),
    /// Under SHA-384.
    Sha384(Transcript<Sha384>),
}

impl Running {
    fn update(&mut self, message: &[u8]) {
        match self {
            Running::Sha256(t) => t.update(message),
            Running::Sha384(t) => t.update(message),
        }
    }

    fn hash(&self) -> Hash {
        match self {
            Running::Sha256(t) => Hash::Sha256(t.hash()),
            Running::Sha384(t) => Hash::Sha384(t.hash()),
        }
    }
}

impl fmt::Debug for Running {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Running::Sha256(_) => "Running::Sha256",
            Running::Sha384(_) => "Running::Sha384",
        })
    }
}

/// A transcript hash, under the hash of the negotiated suite.
pub enum Hash {
    /// A SHA-256 hash.
    Sha256(<Sha256 as Digest>::Output),
    /// A SHA-384 hash.
    Sha384(<Sha384 as Digest>::Output),
}

impl Hash {
    fn as_bytes(&self) -> &[u8] {
        match self {
            Hash::Sha256(h) => h,
            Hash::Sha384(h) => h,
        }
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Hash::Sha256(_) => "Hash::Sha256",
            Hash::Sha384(_) => "Hash::Sha384",
        })
    }
}

impl Hook for NoClientAuth {
    fn request_len(&self) -> usize {
        0
    }

    fn write_request(&self, _: &mut Writer<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn begin(&mut self, _: Running) {}

    fn read(&mut self, _: &[u8]) -> Result<Option<Hash>, Error> {
        Err(Error::UnexpectedMessage)
    }

    fn finished(&mut self) {}

    fn failed(&mut self) {}

    fn peer_scheme(&self) -> Option<SignatureScheme> {
        None
    }
}

/// How far the client's authentication has come. While the connection
/// waits for the client's `Certificate` or `CertificateVerify`, the stage
/// is `AwaitCert` or `AwaitVerify`; it becomes `AwaitFinished` in the
/// step that hands the connection the hash its `Finished` covers, and
/// `Done` in the step the `Finished` checks out.
// the connection lives where the caller puts it, without an allocator,
// so the key cannot be boxed
#[allow(clippy::large_enum_variant)]
enum Stage {
    AwaitCert,
    /// A certificate came; its key checks the `CertificateVerify`.
    AwaitVerify(PeerKey),
    /// `Some` when a `CertificateVerify` checked out, kept across records
    /// until the `Finished` does.
    AwaitFinished(Option<SignatureScheme>),
    Done(Option<SignatureScheme>),
}

impl Stage {
    const fn name(&self) -> &'static str {
        match self {
            Stage::AwaitCert => "AwaitCert",
            Stage::AwaitVerify(_) => "AwaitVerify",
            Stage::AwaitFinished(_) => "AwaitFinished",
            Stage::Done(_) => "Done",
        }
    }
}

/// What a connection that asks for a client certificate keeps: the
/// check, the transcript from the server's flight to the client's
/// `Finished`, and the stage.
pub struct Checked<'k, V> {
    check: ClientCheck<'k, V>,
    transcript: Option<Running>,
    stage: Stage,
}

impl<V> fmt::Debug for Checked<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Checked")
            .field("required", &self.check.required)
            .field("stage", &self.stage.name())
            .finish_non_exhaustive()
    }
}

impl<V: ClientCertVerifier> Hook for Checked<'_, V> {
    fn request_len(&self) -> usize {
        messages::certificate_request_len(self.check.signature_schemes)
    }

    fn write_request(&self, w: &mut Writer<'_>) -> Result<(), Error> {
        messages::certificate_request(w, self.check.signature_schemes)
    }

    fn begin(&mut self, transcript: Running) {
        self.transcript = Some(transcript);
    }

    fn read(&mut self, message: &[u8]) -> Result<Option<Hash>, Error> {
        let transcript = self.transcript.as_mut().ok_or(Error::UnexpectedMessage)?;
        match &self.stage {
            Stage::AwaitCert => {
                let check = &self.check;
                let key = certificate::read(message, &[], check.min_rsa_bits, |leaf, rest| {
                    check.verifier.verify_client_cert(leaf, rest, check.now)
                })?;
                if key.is_none() && check.required {
                    return Err(Error::CertificateRequired);
                }
                transcript.update(message);
                match key {
                    Some(key) => {
                        self.stage = Stage::AwaitVerify(key);
                        Ok(None)
                    }
                    None => {
                        self.stage = Stage::AwaitFinished(None);
                        Ok(Some(transcript.hash()))
                    }
                }
            }
            Stage::AwaitVerify(key) => {
                let scheme = cert_verify::verify(
                    message,
                    Signer::Client,
                    self.check.signature_schemes,
                    key,
                    transcript.hash().as_bytes(),
                )?;
                transcript.update(message);
                self.stage = Stage::AwaitFinished(Some(scheme));
                Ok(Some(transcript.hash()))
            }
            // the connection hands no message over in these stages
            Stage::AwaitFinished(_) | Stage::Done(_) => Err(Error::UnexpectedMessage),
        }
    }

    fn finished(&mut self) {
        if let Stage::AwaitFinished(scheme) = self.stage {
            self.stage = Stage::Done(scheme);
        }
        self.transcript = None;
    }

    fn failed(&mut self) {
        self.transcript = None;
        if !matches!(self.stage, Stage::Done(_)) {
            self.stage = Stage::AwaitCert;
        }
    }

    fn peer_scheme(&self) -> Option<SignatureScheme> {
        match self.stage {
            Stage::Done(scheme) => scheme,
            _ => None,
        }
    }
}

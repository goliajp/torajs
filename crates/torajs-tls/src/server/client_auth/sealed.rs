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

mod transcript;

use core::fmt;

use super::{ClientCertVerifier, ClientCheck, NoClientAuth};
use crate::codec::Writer;
use crate::conn::cert_verify::{self, CERTIFICATE_VERIFY, Signer};
use crate::conn::certificate::{self, CERTIFICATE, PeerKey};
use crate::error::Error;
use crate::registry::SignatureScheme;
use crate::server::messages;

pub use transcript::{Hash, Running};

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

    /// Whether a message of `msg_type` is the one expected next, before
    /// the client's `Finished`.
    fn takes(&self, msg_type: u8) -> bool;

    /// The client's `Finished` checked out.
    fn finished(&mut self);

    /// The connection failed: drops the transcript and any key kept.
    fn failed(&mut self);

    /// The scheme of the client's `CertificateVerify`, once its
    /// `Finished` checked out.
    fn peer_scheme(&self) -> Option<SignatureScheme>;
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

    fn takes(&self, _: u8) -> bool {
        false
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
        messages::certificate_request_len(self.check.signature_schemes, self.check.authorities)
    }

    fn write_request(&self, w: &mut Writer<'_>) -> Result<(), Error> {
        messages::certificate_request(w, self.check.signature_schemes, self.check.authorities)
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

    fn takes(&self, msg_type: u8) -> bool {
        match self.stage {
            Stage::AwaitCert => msg_type == CERTIFICATE,
            Stage::AwaitVerify(_) => msg_type == CERTIFICATE_VERIFY,
            Stage::AwaitFinished(_) | Stage::Done(_) => false,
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

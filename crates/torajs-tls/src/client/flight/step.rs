//! The message a [`ServerFlight`] expects next, which message types it
//! takes there, and the flight's `Debug`, which prints that message, the
//! suite and the server name, never a secret.

use core::fmt;

use super::{FINISHED, ServerFlight};
use crate::client::ClientConfig;
use crate::client::certificate::CERTIFICATE_REQUEST;
use crate::client::encrypted_extensions::ENCRYPTED_EXTENSIONS;
use crate::conn::cert_verify::CERTIFICATE_VERIFY;
use crate::conn::certificate::CERTIFICATE;
use crate::key_schedule::{HashAlgorithm, Suite};

/// The message a [`ServerFlight`] expects next.
pub(super) enum Step {
    EncryptedExtensions,
    CertificateOrRequest,
    Certificate,
    CertificateVerify,
    Finished,
    Complete,
    /// [`ServerFlight::finish`] has run.
    Answered,
    /// A message was refused; the handshake is over.
    Failed,
}

impl<'c, H: HashAlgorithm, V> ServerFlight<'c, H, V> {
    /// The configuration of the `ClientHello` the flight answers.
    pub(in crate::client) const fn config(&self) -> &ClientConfig<'c> {
        &self.config
    }

    /// Whether no message has been read yet.
    pub(in crate::client) const fn is_unread(&self) -> bool {
        matches!(self.step, Step::EncryptedExtensions)
    }

    /// The negotiated cipher suite.
    pub(in crate::client) const fn suite(&self) -> Suite<H> {
        self.suite
    }

    /// Whether a message of `msg_type` may come next.
    pub(crate) fn takes(&self, msg_type: u8) -> bool {
        match self.step {
            Step::EncryptedExtensions => msg_type == ENCRYPTED_EXTENSIONS,
            Step::CertificateOrRequest => {
                msg_type == CERTIFICATE_REQUEST || msg_type == CERTIFICATE
            }
            Step::Certificate => msg_type == CERTIFICATE,
            Step::CertificateVerify => msg_type == CERTIFICATE_VERIFY,
            Step::Finished => msg_type == FINISHED,
            Step::Complete | Step::Answered | Step::Failed => false,
        }
    }
}

impl<H: HashAlgorithm, V> fmt::Debug for ServerFlight<'_, H, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let step = match self.step {
            Step::EncryptedExtensions => "EncryptedExtensions",
            Step::CertificateOrRequest => "CertificateOrRequest",
            Step::Certificate => "Certificate",
            Step::CertificateVerify => "CertificateVerify",
            Step::Finished => "Finished",
            Step::Complete => "Complete",
            Step::Answered => "Answered",
            Step::Failed => "Failed",
        };
        f.debug_struct("ServerFlight")
            .field("suite", &self.suite)
            .field("server_name", &self.authority.server_name)
            .field("next", &step)
            .finish_non_exhaustive()
    }
}

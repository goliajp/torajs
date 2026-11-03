//! The message a [`ServerFlight`] expects next, and the flight's `Debug`,
//! which prints that message, the suite and the server name, never a
//! secret.

use core::fmt;

use super::ServerFlight;
use crate::key_schedule::HashAlgorithm;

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

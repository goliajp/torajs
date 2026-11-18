//! The transcript a [`Checked`](super::Checked) runs from the server's
//! flight to the client's `Finished`, and its hash, each under the hash
//! of the negotiated suite.

use core::fmt;

use torajs_crypto::Digest;
use torajs_crypto::sha2::{Sha256, Sha384};

use crate::key_schedule::Transcript;

/// The running transcript, under the hash of the negotiated suite.
pub enum Running {
    /// Under SHA-256.
    Sha256(Transcript<Sha256>),
    /// Under SHA-384.
    Sha384(Transcript<Sha384>),
}

impl Running {
    pub(super) fn update(&mut self, message: &[u8]) {
        match self {
            Running::Sha256(t) => t.update(message),
            Running::Sha384(t) => t.update(message),
        }
    }

    pub(super) fn hash(&self) -> Hash {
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
    pub(super) fn as_bytes(&self) -> &[u8] {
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

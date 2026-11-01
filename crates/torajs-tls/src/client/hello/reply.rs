//! The client's answers to the server's reply: [`ClientHello::retry`] for
//! a `HelloRetryRequest` and [`ClientHello::agree`] for a `ServerHello`.

use super::super::key_share::{SharedSecret, agree_p256};
use super::super::server_hello::{HelloRetryRequest, ServerHello};
use super::{Changes, ClientHello, Retry};
use crate::cipher_suite::CipherSuite;
use crate::error::Error;
use crate::registry::NamedGroup;

impl ClientHello<'_> {
    /// Answers a `HelloRetryRequest` (§4.1.4): checks it against this
    /// `ClientHello`, and writes the second `ClientHello` as a handshake
    /// message at the start of `out`, returning its length.
    ///
    /// The second message keeps the `Random`, the `legacy_session_id` and
    /// every offer of the first. Its `key_share` holds one P-256 share
    /// when the server selected P-256, and it echoes the server's
    /// `cookie` after `signature_algorithms`. It goes in a record of
    /// version 0x0303 ([`RecordHeader::new`](crate::record::RecordHeader::new)),
    /// not 0x0301 (§5.1). A P-256 share takes the key derived from the
    /// seed drawn by [`new`](Self::new), so no entropy is needed here.
    ///
    /// The transcript then restarts from the first `ClientHello`:
    /// [`Transcript::after_retry`](crate::key_schedule::Transcript::after_retry)
    /// over [`encode`](Self::encode)'s bytes, the `HelloRetryRequest`, and
    /// the message written here.
    ///
    /// # Errors
    ///
    /// - [`Error::UnexpectedMessage`]: this is the second
    ///   `HelloRetryRequest` of the handshake.
    /// - [`Error::IllegalParameter`]: the `legacy_session_id_echo` is not
    ///   the one sent, the cipher suite was not offered, the selected group
    ///   was not offered in `supported_groups` or already has a key share,
    ///   or the request would not change the `ClientHello` (no group to
    ///   change to and no cookie).
    /// - [`Error::BufferTooSmall`] or [`Error::MessageTooLong`]: as
    ///   [`encode`](Self::encode). The request is not taken then, and
    ///   `retry` may be called again with a larger buffer.
    pub fn retry(
        &mut self,
        request: &HelloRetryRequest<'_>,
        out: &mut [u8],
    ) -> Result<usize, Error> {
        if self.retry.is_some() {
            return Err(Error::UnexpectedMessage);
        }
        self.check_echo(request.legacy_session_id_echo())?;
        self.check_offered(request.cipher_suite())?;
        let (group, p256) = match request.selected_group() {
            None if request.cookie().is_none() => return Err(Error::IllegalParameter),
            None => (NamedGroup::X25519, None),
            Some(NamedGroup::Secp256r1) => (NamedGroup::Secp256r1, Some(self.shares.p256_key())),
            // X25519 already has a share; no other group was offered
            Some(_) => return Err(Error::IllegalParameter),
        };
        let changes = Changes {
            p256_public: p256.as_ref().map(|k| k.public_key().to_sec1_uncompressed()),
            cookie: request.cookie(),
        };
        let len = self.encode_message(Some(&changes), out)?;
        self.retry = Some(Retry {
            cipher_suite: request.cipher_suite(),
            group,
            p256,
        });
        Ok(len)
    }

    /// Checks a `ServerHello` against what this client sent (§4.1.3,
    /// §4.1.4, §4.2.8), and computes the (EC)DHE shared secret with the
    /// server's key share (§7.4).
    ///
    /// # Errors
    ///
    /// [`Error::IllegalParameter`] when the `legacy_session_id_echo` is
    /// not the one sent; the cipher suite was not offered or, after a
    /// `HelloRetryRequest`, differs from the one it named; the key share
    /// is not in the group of the client's share; or the server's public
    /// value is malformed: an X25519 value of a length other than 32 or a
    /// point of low order, a P-256 value that is not an uncompressed
    /// point on the curve.
    pub fn agree(&self, server_hello: &ServerHello<'_>) -> Result<SharedSecret, Error> {
        self.check_echo(server_hello.legacy_session_id_echo())?;
        self.check_offered(server_hello.cipher_suite())?;
        let share = server_hello.key_share();
        let (group, p256) = match &self.retry {
            Some(retry) => {
                if server_hello.cipher_suite() != retry.cipher_suite {
                    return Err(Error::IllegalParameter);
                }
                (retry.group, retry.p256.as_ref())
            }
            None => (NamedGroup::X25519, None),
        };
        if share.group() != group {
            return Err(Error::IllegalParameter);
        }
        match p256 {
            Some(key) => agree_p256(key, share.key_exchange()),
            None => self.shares.agree_x25519(share.key_exchange()),
        }
    }

    fn check_echo(&self, echo: &[u8]) -> Result<(), Error> {
        if echo == self.legacy_session_id() {
            Ok(())
        } else {
            Err(Error::IllegalParameter)
        }
    }

    fn check_offered(&self, suite: CipherSuite) -> Result<(), Error> {
        if self.config.cipher_suites().contains(&suite) {
            Ok(())
        } else {
            Err(Error::IllegalParameter)
        }
    }
}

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
    ///
    /// ```
    /// use torajs_crypto::rand::{EntropyError, EntropySource};
    /// use torajs_crypto::sha2::Sha256;
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{ClientConfig, ClientHello, DnsName, ServerHelloMessage};
    /// use torajs_tls::key_schedule::Transcript;
    ///
    /// # struct Os;
    /// # impl EntropySource for Os {
    /// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
    /// #         buf.fill(0x42);
    /// #         Ok(())
    /// #     }
    /// # }
    /// let config = ClientConfig::new()
    ///     .with_server_name(DnsName::new("example.com")?)
    ///     .with_middlebox_compatibility(false);
    /// let mut hello = ClientHello::new(config, &mut Os)?;
    /// let mut first = [0u8; 512];
    /// let first_len = hello.encode(&mut first)?;
    ///
    /// // a HelloRetryRequest that only asks for a cookie to be echoed
    /// let mut request = vec![2, 0, 0, 0, 0x03, 0x03];
    /// request.extend_from_slice(&[
    ///     0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8,
    ///     0x91, 0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8,
    ///     0x33, 0x9c,
    /// ]); // the Random of a HelloRetryRequest
    /// request.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
    /// let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x2c, 0, 6, 0, 4, b'c', b'o', b'o', b'k'];
    /// request.extend_from_slice(&[0, exts.len() as u8]);
    /// request.extend_from_slice(&exts);
    /// request[3] = (request.len() - 4) as u8;
    /// let ServerHelloMessage::HelloRetryRequest(retry) = ServerHelloMessage::parse(&request)? else {
    ///     return Err(Error::UnexpectedMessage);
    /// };
    /// assert_eq!(retry.cookie(), Some(&b"cook"[..]));
    ///
    /// let mut second = [0u8; 512];
    /// let second_len = hello.retry(&retry, &mut second)?;
    /// assert!(second[..second_len].windows(4).any(|w| w == b"cook"));
    ///
    /// // the transcript restarts from the first ClientHello
    /// let mut transcript = Transcript::<Sha256>::after_retry(&first[..first_len]);
    /// transcript.update(&request);
    /// transcript.update(&second[..second_len]);
    /// // a second HelloRetryRequest is refused
    /// assert_eq!(hello.retry(&retry, &mut second), Err(Error::UnexpectedMessage));
    /// # Ok::<(), Error>(())
    /// ```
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
    ///
    /// ```
    /// use torajs_crypto::rand::{EntropyError, EntropySource};
    /// use torajs_crypto::sha2::Sha256;
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{ClientConfig, ClientHello, DnsName, ServerHelloMessage};
    /// use torajs_tls::key_schedule::EarlySecret;
    ///
    /// # struct Os;
    /// # impl EntropySource for Os {
    /// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
    /// #         buf.fill(0x42);
    /// #         Ok(())
    /// #     }
    /// # }
    /// let config = ClientConfig::new()
    ///     .with_server_name(DnsName::new("example.com")?)
    ///     .with_middlebox_compatibility(false);
    /// let hello = ClientHello::new(config, &mut Os)?;
    /// // a ServerHello for TLS_AES_128_GCM_SHA256 with an X25519 key share
    /// let mut message = vec![2, 0, 0, 0, 0x03, 0x03];
    /// message.extend_from_slice(&[0x5a; 32]); // random
    /// message.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
    /// let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x33, 0, 36, 0, 0x1d, 0, 32];
    /// message.extend_from_slice(&[0, (exts.len() + 32) as u8]);
    /// message.extend_from_slice(&exts);
    /// message.extend_from_slice(&[9; 32]); // the server's X25519 public key
    /// message[3] = (message.len() - 4) as u8;
    /// let ServerHelloMessage::ServerHello(server_hello) = ServerHelloMessage::parse(&message)? else {
    ///     return Err(Error::UnexpectedMessage);
    /// };
    ///
    /// let shared = hello.agree(&server_hello)?;
    /// let handshake = EarlySecret::<Sha256>::new().into_handshake_secret(shared.as_bytes());
    /// assert_eq!(handshake.as_bytes().len(), 32);
    /// # Ok::<(), Error>(())
    /// ```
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

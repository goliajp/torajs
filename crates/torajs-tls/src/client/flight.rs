//! [`ServerFlight`]: the server's encrypted handshake messages, read and
//! checked in order, and the client's answer to them.

mod answer;
mod established;
mod server_name;
mod step;

pub use established::Established;
pub(super) use server_name::name_to_verify;
use step::Step;

use super::certificate::{self, Authority, CERTIFICATE_REQUEST};
use super::encrypted_extensions::{self, Negotiated};
use super::{ClientConfig, ClientHello, ServerCertVerifier, ServerCheck, ServerHello, cert_verify};
use crate::conn::certificate::PeerKey;
use crate::conn::message_body;
use crate::error::Error;
use crate::key_schedule::{
    EarlySecret, HandshakeSecret, HandshakeTrafficSecret, HashAlgorithm, Suite, TrafficKey,
    Transcript,
};
use crate::registry::NamedGroup;

/// `finished` (§4).
pub(crate) const FINISHED: u8 = 20;

/// Where a [`ServerFlight`] stands after a message.
///
/// ```
/// use torajs_tls::Error;
/// use torajs_tls::client::{Progress, ServerCertVerifier, ServerFlight};
/// use torajs_tls::key_schedule::HashAlgorithm;
///
/// /// Reads the server's messages, already opened and split, and writes
/// /// the client's answer into `out` once the server's `Finished` is in.
/// fn answer<H: HashAlgorithm, V: ServerCertVerifier>(
///     flight: &mut ServerFlight<'_, H, V>,
///     messages: &[&[u8]],
///     out: &mut [u8],
/// ) -> Result<Option<usize>, Error> {
///     for message in messages {
///         if flight.read(message)? == Progress::Complete {
///             return Ok(Some(flight.finish(out)?.written_len()));
///         }
///     }
///     Ok(None)
/// }
/// ```
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Progress {
    /// The server's flight goes on.
    More,
    /// The server's `Finished` checked out; [`ServerFlight::finish`] gives
    /// the client's answer.
    Complete,
}

/// The client's side of the handshake from the `ServerHello` on: the
/// handshake traffic keys, the server's flight protected under them
/// (`EncryptedExtensions`, an optional `CertificateRequest`,
/// `Certificate`, `CertificateVerify` and `Finished`, §4.3–§4.4), and the
/// client's `Finished`, after which the application traffic secrets are
/// known (§7.1).
///
/// The server's certificate chain is checked by the
/// [`ServerCertVerifier`] the flight is made with, for the server name
/// and time it is made with; this crate never reads a clock. Messages are
/// fed whole, one at a time, with their four-byte header, as opened with
/// [`server_traffic_key`](Self::server_traffic_key); the transcript hash
/// is kept here. A message may span records, and one record may hold
/// several messages (see [`codec::split_handshake_message`](crate::codec::split_handshake_message));
/// the server's `Finished` must end its record (§5.1), which the caller
/// checks.
///
/// `H` is the hash of the negotiated cipher suite.
///
/// The flight starts from the `ServerHello`, here an X25519 one built by
/// hand as in [`ServerHelloMessage`](super::ServerHelloMessage)'s
/// example. An empty `EncryptedExtensions` is read, and the client
/// cannot answer before the server's `Finished`:
///
/// ```
/// use torajs_crypto::rand::{EntropyError, EntropySource};
/// use torajs_crypto::sha2::Sha256;
/// use torajs_tls::Error;
/// use torajs_tls::client::{
///     ClientConfig, ClientHello, DnsName, Progress, ServerCheck, ServerFlight, ServerHelloMessage,
/// };
/// use torajs_tls::key_schedule::Transcript;
/// use torajs_x509::{UnixTime, Verifier};
///
/// # struct Os;
/// # impl EntropySource for Os {
/// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
/// #         buf.fill(0x42);
/// #         Ok(())
/// #     }
/// # }
/// // no legacy_session_id, so the server echoes an empty one
/// let config = ClientConfig::new()
///     .with_server_name(DnsName::new("example.com")?)
///     .with_middlebox_compatibility(false);
/// let hello = ClientHello::new(config, &mut Os)?;
/// let mut out = [0u8; 512];
/// let len = hello.encode(&mut out)?;
/// let mut transcript = Transcript::<Sha256>::new();
/// transcript.update(&out[..len]);
///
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
/// transcript.update(&message);
///
/// let check = ServerCheck::new(Verifier::new(&[]), UnixTime::from_secs(1_800_000_000));
/// let mut flight = ServerFlight::new(&hello, &server_hello, transcript, check)?;
/// // the server's records are opened under flight.server_traffic_key()
/// assert_eq!(flight.read(&[8, 0, 0, 2, 0, 0])?, Progress::More);
/// assert_eq!(flight.finish(&mut out).err(), Some(Error::UnexpectedMessage));
/// # Ok::<(), Error>(())
/// ```
pub struct ServerFlight<'c, H: HashAlgorithm, V> {
    config: ClientConfig<'c>,
    authority: Authority<'c, V>,
    suite: Suite<H>,
    transcript: Transcript<H>,
    /// Taken by [`finish`](Self::finish) for the master secret.
    handshake: Option<HandshakeSecret<H>>,
    client_secret: HandshakeTrafficSecret<H>,
    server_secret: HandshakeTrafficSecret<H>,
    negotiated: Negotiated<'c>,
    /// The group of the server's key share.
    pub(super) group: NamedGroup,
    /// The `ClientHello` was answered with a `HelloRetryRequest` first.
    pub(super) hello_retried: bool,
    /// The server sent a `CertificateRequest`.
    certificate_requested: bool,
    /// The end-entity key, from the `Certificate` to its
    /// `CertificateVerify`.
    peer_key: Option<PeerKey>,
    step: Step,
}

impl<'c, H: HashAlgorithm, V: ServerCertVerifier> ServerFlight<'c, H, V> {
    /// Checks `server_hello` against `hello` and computes the shared
    /// secret ([`ClientHello::agree`]), then the handshake secret and
    /// both handshake traffic secrets (§7.1).
    ///
    /// `transcript` covers the messages up to and including the
    /// `ServerHello`; after a `HelloRetryRequest` it starts from
    /// [`Transcript::after_retry`]. `check` says how the server's chain
    /// is checked: by which verifier, at what time, and for which name
    /// when the configuration sends none in `server_name` (see
    /// [`ServerCheck`]).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidServerName`] when `check` names no server and the
    /// configuration sends no name, or names one other than the name it
    /// sends; the errors of [`ClientHello::agree`];
    /// [`Error::HashMismatch`] when `H` is not the hash of the server's
    /// cipher suite.
    pub fn new(
        hello: &ClientHello<'c>,
        server_hello: &ServerHello<'_>,
        transcript: Transcript<H>,
        check: ServerCheck<'c, V>,
    ) -> Result<Self, Error> {
        let (verifier, server_name, now) = check.into_parts();
        let server_name = name_to_verify(hello.config(), server_name)?;
        let shared = hello.agree(server_hello)?;
        let suite =
            Suite::from_cipher_suite(server_hello.cipher_suite()).ok_or(Error::HashMismatch)?;
        let hello_hash = transcript.hash();
        let handshake = EarlySecret::<H>::new().into_handshake_secret(shared.as_bytes());
        Ok(ServerFlight {
            config: *hello.config(),
            authority: Authority {
                verifier,
                server_name,
                now,
            },
            suite,
            client_secret: handshake.client_handshake_traffic_secret(&hello_hash),
            server_secret: handshake.server_handshake_traffic_secret(&hello_hash),
            handshake: Some(handshake),
            transcript,
            negotiated: Negotiated::default(),
            group: server_hello.key_share().group(),
            hello_retried: hello.is_retried(),
            certificate_requested: false,
            peer_key: None,
            step: Step::EncryptedExtensions,
        })
    }

    /// The configuration of the `ClientHello` the flight answers.
    pub(super) const fn config(&self) -> &ClientConfig<'c> {
        &self.config
    }

    /// Whether no message has been read yet.
    pub(super) const fn is_unread(&self) -> bool {
        matches!(self.step, Step::EncryptedExtensions)
    }

    /// The negotiated cipher suite.
    pub(super) const fn suite(&self) -> Suite<H> {
        self.suite
    }

    /// The key that opens the server's handshake records.
    #[must_use]
    pub fn server_traffic_key(&self) -> TrafficKey {
        self.server_secret.traffic_key(self.suite)
    }

    /// The key that protects the client's handshake records, the ones
    /// [`finish`](Self::finish) writes the messages of.
    #[must_use]
    pub fn client_traffic_key(&self) -> TrafficKey {
        self.client_secret.traffic_key(self.suite)
    }

    /// Reads the server's next handshake message (header included),
    /// checks it, and adds it to the transcript.
    ///
    /// After any error the flight is over: every later call fails with
    /// [`Error::UnexpectedMessage`].
    ///
    /// # Errors
    ///
    /// - [`Error::UnexpectedMessage`]: not the message expected here, or
    ///   the flight is complete or failed.
    /// - `EncryptedExtensions` (§4.3.1, RFC 6066 §3, RFC 7301 §3.1, RFC
    ///   8449 §4): [`Error::DecodeError`] for malformed data or a
    ///   `server_name` that is not empty; [`Error::IllegalParameter`] for
    ///   an extension listed twice, one defined for other messages
    ///   (`supported_versions`, `key_share`, `signature_algorithms`,
    ///   `cookie`), an ALPN answer that is not exactly one offered
    ///   protocol, or a `record_size_limit` below 64;
    ///   [`Error::UnsupportedExtension`] for any extension the client did
    ///   not offer.
    /// - `CertificateRequest` (§4.3.2): [`Error::DecodeError`] for
    ///   malformed data or a `certificate_request_context` that is not
    ///   empty, which the handshake does not allow (post-handshake
    ///   authentication, §4.6.2, is not handled by this release),
    ///   or an extension listed twice; [`Error::MissingExtension`]
    ///   without `signature_algorithms`; [`Error::IllegalParameter`] for
    ///   an extension defined for other messages.
    /// - `Certificate` (§4.4.2): [`Error::DecodeError`] for an empty list
    ///   or certificate; [`Error::IllegalParameter`] for a non-empty
    ///   `certificate_request_context`; [`Error::UnsupportedExtension`]
    ///   for an entry with extensions; [`Error::UnsupportedCertificate`]
    ///   for an end-entity key TLS cannot sign with, an RSA key under
    ///   the configuration's floor or over 4096 bits, a key usage without
    ///   `digitalSignature`, or more than
    ///   [`MAX_INTERMEDIATES`](super::MAX_INTERMEDIATES) other
    ///   certificates; [`Error::Certificate`] when the certificate does not
    ///   parse or the verifier refuses the chain.
    /// - `CertificateVerify` (§4.4.3): [`Error::IllegalParameter`] for a
    ///   scheme not offered, a PKCS #1 v1.5 scheme, or one that does not
    ///   fit the key; [`Error::BadSignature`] when the signature does not
    ///   verify.
    /// - `Finished` (§4.4.4): [`Error::DecodeError`] for a `verify_data`
    ///   that is not `Hash.length` bytes, else [`Error::BadFinished`].
    pub fn read(&mut self, message: &[u8]) -> Result<Progress, Error> {
        let step = core::mem::replace(&mut self.step, Step::Failed);
        let next = self.advance(step, message)?;
        self.transcript.update(message);
        self.step = next;
        Ok(match self.step {
            Step::Complete => Progress::Complete,
            _ => Progress::More,
        })
    }

    fn advance(&mut self, step: Step, message: &[u8]) -> Result<Step, Error> {
        Ok(match step {
            Step::EncryptedExtensions => {
                self.negotiated = encrypted_extensions::read(message, &self.config)?;
                Step::CertificateOrRequest
            }
            Step::CertificateOrRequest if message.first() == Some(&CERTIFICATE_REQUEST) => {
                certificate::read_request(message)?;
                self.certificate_requested = true;
                Step::Certificate
            }
            Step::CertificateOrRequest | Step::Certificate => {
                let key = certificate::read(message, &self.config, &self.authority)?;
                self.peer_key = Some(key);
                Step::CertificateVerify
            }
            Step::CertificateVerify => {
                let key = self.peer_key.take().ok_or(Error::UnexpectedMessage)?;
                let hash = self.transcript.hash();
                let scheme = cert_verify::verify(message, &self.config, &key, hash.as_ref())?;
                self.negotiated.signature_scheme = Some(scheme);
                Step::Finished
            }
            Step::Finished => {
                let verify_data = message_body(message, FINISHED)?;
                self.server_secret
                    .finished_key()
                    .verify(&self.transcript.hash(), verify_data)?;
                Step::Complete
            }
            Step::Complete | Step::Answered | Step::Failed => return Err(Error::UnexpectedMessage),
        })
    }
}

#[cfg(test)]
mod tests;

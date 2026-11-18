//! [`Connection`], the server's side of a TLS 1.3 connection over two
//! buffers the caller owns.

mod accessors;
mod flight;
mod handshake;
mod hello;
mod outgoing;
mod records;
mod state;

use core::fmt;

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::EntropySource;

use super::ServerConfig;
use super::client_auth::sealed::Hook;
use super::client_auth::{ClientAuth, ClientCertVerifier, ClientCheck, NoClientAuth};
use super::rng::Drbg;
use crate::conn::{Closing, RecvBuf, SendBuf};
use crate::error::Error;
use crate::record::MIN_BUFFER_LEN;
use state::{Link, State};

/// The size of each buffer a server [`Connection`] is meant to get:
/// twice [`MIN_BUFFER_LEN`].
///
/// The receive buffer holds the part of a handshake message received so
/// far and, behind it, one whole record, so `n` bytes take a
/// `ClientHello`, or a client's `Certificate`, of up to
/// `n - MIN_BUFFER_LEN + 1` bytes. The send buffer holds the server's
/// whole first flight at once: the `ServerHello` and the protected
/// `EncryptedExtensions`, `CertificateRequest` when the server asks for
/// a client certificate, `Certificate`, `CertificateVerify` and
/// `Finished`, here for a certificate chain of up to about 32 000 bytes.
pub const RECOMMENDED_BUFFER_LEN: usize = 2 * MIN_BUFFER_LEN;

/// A server connection: the client's `ClientHello`, the server's answer
/// up to its `Finished` and the client's `Finished`, then application
/// data, `KeyUpdate` and closure (RFC 8446 §4–§6), over a receive buffer
/// and a send buffer the caller lends it.
///
/// `A` says what the server does about client certificates. A
/// connection made with [`new`](Self::new) asks for none
/// ([`NoClientAuth`]); one made with
/// [`with_client_check`](Connection::with_client_check) sends a
/// `CertificateRequest` after `EncryptedExtensions` and reads the
/// client's `Certificate` and `CertificateVerify` before its `Finished`
/// (§4.3.2, §4.4.2, §4.4.3), as its [`ClientCheck`] says.
///
/// The connection does no I/O and works as the client's
/// [`Connection`](crate::client::Connection) does: bytes from the network
/// go in through [`recv_buf`](Self::recv_buf) and
/// [`recv_ack`](Self::recv_ack), application data comes out through
/// [`read_plain`](Self::read_plain) and [`read_ack`](Self::read_ack),
/// goes in through [`write_plain`](Self::write_plain) and
/// [`encrypt_in_place`](Self::encrypt_in_place), and records leave
/// through [`send_buf`](Self::send_buf) and [`send_ack`](Self::send_ack).
///
/// The server chooses its most preferred cipher suite the client offers,
/// its most preferred group in which the client sent a key share (else
/// it asks for one with a `HelloRetryRequest`), its most preferred
/// signing scheme that its key signs with and the client accepts, and its
/// most preferred ALPN protocol the client lists. When the group agreed
/// on is not its first, its
/// `EncryptedExtensions` lists all its groups in `supported_groups`
/// (§4.2.7). The dummy `change_cipher_spec` of the middlebox
/// compatibility mode goes out right after the server's first handshake
/// message, whether or not the client's `legacy_session_id` is empty
/// (§D.4); the client's are dropped from its first `ClientHello` up to
/// its `Finished` (§5), 32 at most: the 33rd is an `unexpected_message`,
/// a bound on the work a peer can make the server do, as BoringSSL sets.
/// The server accepts no 0-RTT data: when the client
/// offers it, its 0-RTT records are skipped, up to 16 384 bytes of
/// fragments (§4.2.10). The server's whole first flight is written at once,
/// in records no longer than the client's `record_size_limit` allows
/// (RFC 8449), so the send buffer must have room for all of it. The
/// server sends application data once the client's `Finished` is in.
///
/// Once an operation fails the connection is over: the error is kept,
/// what was received is dropped, the secrets and keys are wiped (the
/// write key once the alert for the error, if any, is written), and the
/// alert waits in [`send_buf`](Self::send_buf). A call refused with
/// [`Error::InvalidCall`] leaves the connection as it was. Received after
/// the handshake, `close_notify` ends the reading side only.
///
/// `Debug` prints the state, never a secret.
///
/// ```
/// use torajs_crypto::cpu::CpuFeatures;
/// use torajs_crypto::rand::EntropySource;
/// use torajs_tls::server::{Connection, RECOMMENDED_BUFFER_LEN, ServerConfig};
/// use torajs_tls::{AlertDescription, Error};
///
/// /// A server connection that has read a ClientHello of TLS 1.2 only.
/// fn refuse_tls12(config: ServerConfig<'_>, os: &mut impl EntropySource) -> Result<(), Error> {
///     let (mut recv, mut send) = ([0u8; RECOMMENDED_BUFFER_LEN], [0u8; RECOMMENDED_BUFFER_LEN]);
///     let cpu = CpuFeatures::compile_time();
///     let mut conn = Connection::new(config, os, cpu, &mut recv, &mut send)?;
///     let mut hello = vec![0x16, 0x03, 0x01, 0x00, 0x2d, 0x01, 0x00, 0x00, 0x29, 0x03, 0x03];
///     hello.extend_from_slice(&[0; 32]); // random
///     hello.extend_from_slice(&[0, 0, 2, 0x13, 0x01, 1, 0]); // session id, suites, compression
///     conn.recv_buf()[..hello.len()].copy_from_slice(&hello);
///     assert_eq!(conn.recv_ack(hello.len()), Err(Error::ProtocolVersion));
///     // the protocol_version alert waits in send_buf
///     assert_eq!(conn.send_buf(), [0x15, 0x03, 0x03, 0x00, 0x02, 0x02, 70]);
///     Ok(())
/// }
/// ```
pub struct Connection<'c, 'b, A: ClientAuth = NoClientAuth> {
    recv: RecvBuf<'b>,
    state: State,
    link: Link<'c, 'b>,
    auth: A::Keep,
}

impl<'c, 'b> Connection<'c, 'b> {
    /// Starts a connection that waits for a `ClientHello`. The random
    /// values of the connection (the server's `Random`, its key share and
    /// the randomness of its signature) come from a seed drawn from
    /// `entropy` here; `cpu` selects the hardware or the portable code of
    /// the record protection.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when a buffer is shorter than
    /// [`MIN_BUFFER_LEN`]; [`Error::EntropyFailed`] when `entropy` fails.
    pub fn new(
        config: ServerConfig<'c>,
        entropy: &mut impl EntropySource,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        Connection::start(config, NoClientAuth, entropy, cpu, recv, send)
    }
}

impl<'c, 'b, 'k, V: ClientCertVerifier> Connection<'c, 'b, ClientCheck<'k, V>> {
    /// Starts a connection that asks the client for a certificate and
    /// checks it with `check`; otherwise as [`new`](Connection::new).
    ///
    /// The client's `Certificate` must carry an empty
    /// `certificate_request_context` and no extensions on its entries;
    /// its end-entity key must be one TLS can sign with (ECDSA on P-256
    /// or P-384, RSA of `check`'s floor up to 4096 bits, key usage
    /// allowing `digitalSignature`) before the verifier sees the chain;
    /// its `CertificateVerify` must use a scheme of `check`'s list.
    /// [`peer_signature_scheme`](Connection::peer_signature_scheme) tells
    /// whether the client authenticated.
    ///
    /// # Errors
    ///
    /// As [`new`](Connection::new).
    ///
    /// ```
    /// use torajs_crypto::cpu::CpuFeatures;
    /// use torajs_crypto::rand::EntropySource;
    /// use torajs_tls::Error;
    /// use torajs_tls::server::{ClientCheck, Connection, ServerConfig};
    /// use torajs_tls::torajs_x509::{TrustAnchor, UnixTime, Verifier};
    ///
    /// /// A connection that lets in only clients with a certificate from
    /// /// one of `roots`.
    /// fn authenticating<'a>(
    ///     config: ServerConfig<'a>,
    ///     roots: &'a [TrustAnchor<'a>],
    ///     now: UnixTime,
    ///     os: &mut impl EntropySource,
    ///     recv: &'a mut [u8],
    ///     send: &'a mut [u8],
    /// ) -> Result<Connection<'a, 'a, ClientCheck<'a, Verifier<'a>>>, Error> {
    ///     let check = ClientCheck::required(Verifier::new(roots), now);
    ///     let cpu = CpuFeatures::compile_time();
    ///     Connection::with_client_check(config, check, os, cpu, recv, send)
    /// }
    /// ```
    pub fn with_client_check(
        config: ServerConfig<'c>,
        check: ClientCheck<'k, V>,
        entropy: &mut impl EntropySource,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        Connection::start(config, check, entropy, cpu, recv, send)
    }
}

impl<'c, 'b, A: ClientAuth> Connection<'c, 'b, A> {
    fn start(
        config: ServerConfig<'c>,
        auth: A,
        entropy: &mut impl EntropySource,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        if recv.len() < MIN_BUFFER_LEN || send.len() < MIN_BUFFER_LEN {
            return Err(Error::BufferTooSmall);
        }
        let drbg = Drbg::new(entropy).map_err(|_| Error::EntropyFailed)?;
        Ok(Connection {
            recv: RecvBuf::new(recv),
            state: State::Hello,
            link: Link::new(config, drbg, SendBuf::new(send), cpu),
            auth: auth.keep(),
        })
    }

    /// The free space of the receive buffer, for bytes from the network;
    /// empty once the connection failed or the client's `close_notify`
    /// arrived, and while the buffer is full of application data not
    /// read yet.
    pub fn recv_buf(&mut self) -> &mut [u8] {
        if self.link.peer_closed || matches!(self.state, State::Failed(_)) {
            return &mut [];
        }
        &mut self.recv.buf[self.recv.end..]
    }

    /// `len` bytes were written at the start of
    /// [`recv_buf`](Self::recv_buf); processes every whole record among
    /// the bytes received, as long as no application data waits to be
    /// read.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] when `len` exceeds what `recv_buf` offered;
    /// otherwise any error of the protocol, which ends the connection.
    pub fn recv_ack(&mut self, len: usize) -> Result<(), Error> {
        self.check_failed()?;
        if len > self.recv.buf.len() - self.recv.end || (len > 0 && self.link.peer_closed) {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        self.recv.end += len;
        self.process()
    }

    /// The application data received and not read yet. Empty when none
    /// waits; [`peer_closed`](Self::peer_closed) tells whether more can
    /// come.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::Connection;
    ///
    /// /// Moves the application data received so far into `out`.
    /// fn take(conn: &mut Connection<'_, '_>, out: &mut Vec<u8>) -> Result<(), Error> {
    ///     let plain = conn.read_plain();
    ///     let n = plain.len();
    ///     out.extend_from_slice(plain);
    ///     conn.read_ack(n)
    /// }
    /// ```
    #[must_use]
    pub fn read_plain(&self) -> &[u8] {
        &self.recv.buf[self.recv.plain.clone()]
    }

    /// `len` bytes of [`read_plain`](Self::read_plain) were read. Once all
    /// are, the records received behind them are processed.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] when `len` exceeds what `read_plain`
    /// holds; otherwise as [`recv_ack`](Self::recv_ack).
    ///
    /// [`read_plain`](Self::read_plain)'s example reads everything and
    /// acknowledges it.
    pub fn read_ack(&mut self, len: usize) -> Result<(), Error> {
        self.check_failed()?;
        if len > self.recv.plain.len() {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        self.recv.plain.start += len;
        if !self.recv.plain.is_empty() {
            return Ok(());
        }
        self.recv.plain = 0..0;
        self.recv.compact();
        self.process()
    }

    fn check_failed(&self) -> Result<(), Error> {
        match self.state {
            State::Failed(error) => Err(error),
            _ => Ok(()),
        }
    }

    fn check_writable(&self) -> Result<(), Error> {
        self.check_failed()?;
        if !self.state.is_traffic() || self.link.closing != Closing::Open {
            return Err(Error::InvalidCall);
        }
        Ok(())
    }

    fn process(&mut self) -> Result<(), Error> {
        loop {
            match records::step(
                &mut self.state,
                &mut self.link,
                &mut self.recv,
                &mut self.auth,
            ) {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => return Err(self.fail(error)),
            }
        }
        self.flush()
    }

    fn flush(&mut self) -> Result<(), Error> {
        records::flush(&mut self.state, &mut self.link).map_err(|error| self.fail(error))
    }

    /// Ends the connection with `error`: drops what was received and the
    /// keys, and writes the alert for the error when there is room.
    fn fail(&mut self, error: Error) -> Error {
        self.state = State::Failed(error);
        self.auth.failed();
        self.recv.plain = 0..0;
        self.link.rx = None;
        self.link.key_update.due = None;
        self.link.alert_due = error.alert();
        // the alert for a failure has nothing more to fail
        let _ = records::flush(&mut self.state, &mut self.link);
        error
    }
}

impl<A: ClientAuth> fmt::Debug for Connection<'_, '_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("state", &self.state.name())
            .field("client_auth", &(self.auth.request_len() != 0))
            .field("cipher_suite", &self.link.suite)
            .field("peer_closed", &self.link.peer_closed)
            .field("closing", &self.link.closing)
            .field("unread", &self.recv.plain.len())
            .field("unsent", &self.link.send.pending().len())
            .finish_non_exhaustive()
    }
}

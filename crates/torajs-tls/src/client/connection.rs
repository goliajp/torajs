//! [`Connection`], the client's side of a TLS 1.3 connection over two
//! buffers the caller owns.

mod accessors;
mod flight_records;
mod handshake;
#[cfg(feature = "tls12")]
mod handshake12;
#[cfg(not(feature = "tls12"))]
#[path = "connection/handshake12_off.rs"]
mod handshake12;
#[cfg(feature = "tls12")]
mod link12;
#[cfg(not(feature = "tls12"))]
#[path = "connection/link12_off.rs"]
mod link12;
mod outgoing;
mod records;
mod start;
mod state;

use core::fmt;

pub use outgoing::KeyUpdateRequest;

use state::{Closing, Link, State};

use super::ServerCertVerifier;
use crate::conn::RecvBuf;
use crate::error::Error;
use crate::record::MIN_BUFFER_LEN;

/// The size of the receive buffer a [`Connection`] is meant to get:
/// twice [`MIN_BUFFER_LEN`].
///
/// The receive buffer holds the part of a handshake message received so
/// far and, behind it, one whole record, so `n` bytes take any message
/// of up to `n - MIN_BUFFER_LEN + 1` bytes: here 16 646, enough for the
/// server's `Certificate` with a usual chain. A message the buffer cannot
/// take ends the handshake with [`Error::HandshakeMessageTooLarge`]: as
/// soon as its header comes when it is longer than `n` less one record's
/// overhead, else when it does not fit with the record that brings its
/// rest. The send buffer needs no more than `MIN_BUFFER_LEN`.
pub const RECOMMENDED_BUFFER_LEN: usize = 2 * MIN_BUFFER_LEN;

/// A client connection: the handshake from its `ClientHello` to its
/// `Finished`, then application data, `KeyUpdate` and closure (RFC 8446
/// §4–§6), over a receive buffer and a send buffer the caller lends it.
///
/// The connection does no I/O. The caller moves bytes between the
/// buffers and the network, in the manner of BearSSL's engine:
///
/// | from the network | to the application | from the application | to the network |
/// |---|---|---|---|
/// | [`recv_buf`](Self::recv_buf), then [`recv_ack`](Self::recv_ack) | [`read_plain`](Self::read_plain), then [`read_ack`](Self::read_ack) | [`write_plain`](Self::write_plain), then [`encrypt_in_place`](Self::encrypt_in_place) | [`send_buf`](Self::send_buf), then [`send_ack`](Self::send_ack) |
///
/// Received records are opened in place in the receive buffer, whose
/// application data is read out of it directly; application data is
/// written straight into the send buffer and protected there. Records go
/// out with no padding and the content type hidden inside (§5.2, §5.4),
/// no longer than the server's `record_size_limit` allows (RFC 8449).
/// Each buffer must hold at least [`MIN_BUFFER_LEN`] bytes, and the
/// receive buffer should hold [`RECOMMENDED_BUFFER_LEN`]; a server
/// handshake message longer than the receive buffer less one record, or
/// that does not fit with the record that brings its rest, ends the
/// connection with [`Error::HandshakeMessageTooLarge`].
///
/// Along the way the connection sends the dummy `change_cipher_spec` of
/// the middlebox compatibility mode right before its second flight, or
/// before the alert of a failure if that is protected and comes first
/// (§D.4), and drops the server's, 32 at most: the 33rd is an
/// `unexpected_message`, a bound on the work a peer can make the client
/// do, as BoringSSL sets; drops `NewSessionTicket`s after
/// checking their form, since it resumes no session (§4.6.1); answers a `KeyUpdate` that
/// asks for one as soon as it reads it, the answer then waiting in
/// [`send_buf`](Self::send_buf), one answer for all the requests that
/// come while an answer still waits for room (§4.6.3); refuses a `CertificateRequest` after the
/// handshake, having not offered `post_handshake_auth` (§4.6.2); and
/// replaces its own key before the record limit of §5.5.
///
/// Once an operation fails the connection is over: the error is kept,
/// what was received is dropped, the secrets and keys are wiped (the
/// write key once the alert for the error, if any, is written), and the
/// alert waits in [`send_buf`](Self::send_buf). From then on
/// [`send_buf`](Self::send_buf) and [`send_ack`](Self::send_ack) work as
/// before, so that the alert can go out, [`recv_buf`](Self::recv_buf)
/// and [`read_plain`](Self::read_plain) are empty, and every other
/// operation returns the same error. A call refused with
/// [`Error::InvalidCall`] leaves the connection as it was. Received after
/// the handshake, `close_notify` ends the reading side only; the client
/// still writes until [`close`](Self::close).
///
/// Secrets and keys are wiped when replaced, on failure and on drop;
/// application data stays in the caller's buffers, which the caller
/// wipes if it needs to. `Debug` prints the state, never a secret.
///
/// ```
/// use torajs_crypto::cpu::CpuFeatures;
/// use torajs_crypto::rand::{EntropyError, EntropySource};
/// use torajs_tls::client::{
///     ClientConfig, ClientHello, Connection, DnsName, RECOMMENDED_BUFFER_LEN, ServerCheck,
/// };
/// use torajs_tls::torajs_x509::{UnixTime, Verifier};
/// use torajs_tls::{AlertDescription, Error, MIN_BUFFER_LEN};
///
/// # struct Os;
/// # impl EntropySource for Os {
/// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
/// #         buf.fill(7);
/// #         Ok(())
/// #     }
/// # }
/// let config = ClientConfig::new().with_server_name(DnsName::new("example.com")?);
/// let hello = ClientHello::new(config, &mut Os)?;
/// let check = ServerCheck::new(Verifier::new(&[]), UnixTime::from_secs(1_800_000_000));
/// let (mut recv, mut send) = ([0u8; RECOMMENDED_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
/// let cpu = CpuFeatures::compile_time();
/// let mut conn = Connection::new(hello, check, cpu, &mut recv, &mut send)?;
///
/// // the ClientHello record goes out first
/// assert_eq!(conn.send_buf()[..3], [0x16, 0x03, 0x01]);
/// let sent = conn.send_buf().len();
/// conn.send_ack(sent)?;
///
/// // what comes back goes in through recv_buf: here a fatal alert
/// let reply = [0x15, 0x03, 0x03, 0x00, 0x02, 0x02, 0x28];
/// conn.recv_buf()[..reply.len()].copy_from_slice(&reply);
/// let refused = Error::PeerAlert(AlertDescription::HandshakeFailure);
/// assert_eq!(conn.recv_ack(reply.len()), Err(refused));
/// assert_eq!(conn.error(), Some(refused));
/// # Ok::<(), torajs_tls::Error>(())
/// ```
pub struct Connection<'c, 'b, V> {
    recv: RecvBuf<'b>,
    state: State<'c, V>,
    link: Link<'c, 'b>,
}

impl<'c, 'b, V: ServerCertVerifier> Connection<'c, 'b, V> {
    /// The free space of the receive buffer, for bytes from the network;
    /// empty once the connection failed or the server's `close_notify`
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
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Moves the application data received so far into `out`.
    /// fn take<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>, out: &mut Vec<u8>) -> Result<(), Error> {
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
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Reads one line of a text protocol, if a whole one has arrived; the
    /// /// bytes behind it stay for the next call.
    /// fn read_line<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>) -> Result<Option<String>, Error> {
    ///     let plain = conn.read_plain();
    ///     let Some(end) = plain.iter().position(|&b| b == b'\n') else {
    ///         return Ok(None);
    ///     };
    ///     let line = String::from_utf8_lossy(&plain[..end]).into_owned();
    ///     conn.read_ack(end + 1)?;
    ///     Ok(Some(line))
    /// }
    /// ```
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
            match records::step(&mut self.state, &mut self.link, &mut self.recv) {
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
        self.recv.plain = 0..0;
        self.link.rx = None;
        self.link.key_update.due = None;
        self.link.alert_due = error.alert();
        // the alert for a failure has nothing more to fail
        let _ = records::flush(&mut self.state, &mut self.link);
        error
    }
}

impl<V> fmt::Debug for Connection<'_, '_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("state", &self.state.name())
            .field("cipher_suite", &self.link.suite)
            .field("peer_closed", &self.link.peer_closed)
            .field("closing", &self.link.closing)
            .field("unread", &self.recv.plain.len())
            .field("unsent", &self.link.send.pending().len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;

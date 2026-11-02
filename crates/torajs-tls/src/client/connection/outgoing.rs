//! The sending side of a [`Connection`]: application data, `KeyUpdate`
//! and `close_notify`.

use torajs_crypto::aead::TAG_LEN;

use super::Connection;
use super::state::{Closing, key_worn_out};
use crate::client::ServerCertVerifier;
use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN};

/// The `request_update` field of a `KeyUpdate` (RFC 8446 §4.6.3): whether
/// the peer is asked to update its own sending key in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyUpdateRequest {
    /// `update_not_requested` (0): only the sender's key changes.
    NotRequested,
    /// `update_requested` (1): the peer answers with a `KeyUpdate` of its
    /// own.
    Requested,
}

impl<V: ServerCertVerifier> Connection<'_, '_, V> {
    /// Room for application data to send, in the send buffer: write up to
    /// its length, then call [`encrypt_in_place`](Self::encrypt_in_place)
    /// before any call that may write into the send buffer
    /// ([`recv_ack`](Self::recv_ack), [`read_ack`](Self::read_ack),
    /// [`send_ack`](Self::send_ack), `write_plain`,
    /// [`key_update`](Self::key_update), [`close`](Self::close)), each of
    /// which withdraws the room unless refused with
    /// [`Error::InvalidCall`]. It holds no more than one record's content,
    /// and is empty while the send buffer is too full for another record
    /// or a record the client owes the server waits for room.
    ///
    /// Before handing out room under a key that nears its limit (§5.5),
    /// or when the server asked for a `KeyUpdate` (§4.6.3), the client
    /// sends one and switches to the next key.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes and after
    /// [`close`](Self::close); the connection's error once it failed.
    pub fn write_plain(&mut self) -> Result<&mut [u8], Error> {
        self.check_writable()?;
        self.link.offer = None;
        let worn = matches!(
            (&self.link.tx, self.link.suite),
            (Some(tx), Some(suite)) if key_worn_out(tx, suite.aead())
        );
        if worn || self.link.answer_due {
            self.link.key_update.get_or_insert(false);
        }
        self.flush()?;
        let max = if self.link.key_update.is_some() {
            0
        } else {
            let room = self.link.send.room().len();
            let overhead = HEADER_LEN + 1 + TAG_LEN;
            room.saturating_sub(overhead).min(self.link.max_content)
        };
        if max == 0 {
            return Ok(&mut []);
        }
        self.link.offer = Some(max);
        Ok(&mut self.link.send.room()[HEADER_LEN..HEADER_LEN + max])
    }

    /// Protects the first `len` bytes of the room
    /// [`write_plain`](Self::write_plain) just returned as one
    /// application data record, and queues it for sending.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] when no room from `write_plain` stands, or
    /// `len` exceeds it; the connection's error once it failed.
    pub fn encrypt_in_place(&mut self, len: usize) -> Result<(), Error> {
        self.check_failed()?;
        if len > self.link.offer.ok_or(Error::InvalidCall)? {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        let tx = self.link.tx.as_mut().ok_or(Error::InvalidCall)?;
        let record = self.link.send.room();
        match tx.seal(ContentType::ApplicationData, record, len, 0) {
            Ok(sealed) => {
                self.link.send.commit(sealed);
                Ok(())
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    /// The records waiting to be sent to the network.
    #[must_use]
    pub fn send_buf(&self) -> &[u8] {
        self.link.send.pending()
    }

    /// `len` bytes of [`send_buf`](Self::send_buf) were sent. Records the
    /// client owes the server and could not fit before are written now.
    /// This works after a failure too, to send the alert for it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] when `len` exceeds what `send_buf` holds.
    pub fn send_ack(&mut self, len: usize) -> Result<(), Error> {
        if len > self.link.send.pending().len() {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        self.link.send.ack(len);
        self.flush()
    }

    /// Sends a `KeyUpdate` (§4.6.3) and switches to the next key; with
    /// [`KeyUpdateRequest::Requested`], asks the server to do the same.
    /// Two calls before the first is written send one `KeyUpdate`, which
    /// asks when either did.
    ///
    /// # Errors
    ///
    /// As [`write_plain`](Self::write_plain).
    pub fn key_update(&mut self, request: KeyUpdateRequest) -> Result<(), Error> {
        self.check_writable()?;
        self.link.offer = None;
        let request_peer = request == KeyUpdateRequest::Requested;
        let request = self.link.key_update.unwrap_or(false) || request_peer;
        self.link.key_update = Some(request);
        self.link.rx_update_requested |= request_peer;
        self.flush()
    }

    /// Sends `close_notify` (§6.1): the client writes nothing after it,
    /// but goes on reading until the server's own. A second call does
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes; the
    /// connection's error once it failed.
    pub fn close(&mut self) -> Result<(), Error> {
        self.check_failed()?;
        if !self.state.is_traffic() {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        if self.link.closing == Closing::Open {
            self.link.closing = Closing::Due;
        }
        self.flush()
    }
}

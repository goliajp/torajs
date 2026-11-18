//! The sending side of a server [`Connection`]: application data,
//! `KeyUpdate` and `close_notify`.

use torajs_crypto::aead::TAG_LEN;

use super::Connection;
use crate::client::KeyUpdateRequest;
use crate::conn::{self, Closing, key_worn_out};
use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN};
use crate::server::client_auth::ClientAuth;

impl<A: ClientAuth> Connection<'_, '_, A> {
    /// Room for application data to send, in the send buffer: write up to
    /// its length, then call [`encrypt_in_place`](Self::encrypt_in_place)
    /// before any call that may write into the send buffer, each of which
    /// withdraws the room unless refused with [`Error::InvalidCall`]. It
    /// holds no more than one record's content (within the client's
    /// `record_size_limit`), and is empty while the send buffer is too
    /// full for another record or a record the server owes the client
    /// waits for room.
    ///
    /// Before handing out room under a key that nears its limit (§5.5),
    /// the server sends a `KeyUpdate` and switches to the next key. The
    /// one answering a client's request (§4.6.3) does not wait for this:
    /// it is written as the request is read, by
    /// [`recv_ack`](Self::recv_ack) or [`read_ack`](Self::read_ack), and
    /// only waits for room in the send buffer.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the client's `Finished` and after
    /// [`close`](Self::close); the connection's error once it failed.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::Connection;
    ///
    /// /// Queues as much of `data` as fits and returns how much that was.
    /// fn queue(conn: &mut Connection<'_, '_>, data: &[u8]) -> Result<usize, Error> {
    ///     let mut done = 0;
    ///     while done < data.len() {
    ///         let room = conn.write_plain()?;
    ///         if room.is_empty() {
    ///             break;
    ///         }
    ///         let n = room.len().min(data.len() - done);
    ///         room[..n].copy_from_slice(&data[done..done + n]);
    ///         conn.encrypt_in_place(n)?;
    ///         done += n;
    ///     }
    ///     Ok(done)
    /// }
    /// ```
    pub fn write_plain(&mut self) -> Result<&mut [u8], Error> {
        self.check_writable()?;
        self.link.offer = None;
        let worn = matches!(
            (&self.link.tx, self.link.suite),
            (Some(tx), Some(suite)) if key_worn_out(tx, suite.aead())
        );
        if worn {
            self.link.key_update.due.get_or_insert(false);
        }
        self.flush()?;
        let max = if self.link.key_update.due.is_some() {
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
    ///
    /// [`write_plain`](Self::write_plain)'s example fills the room and
    /// protects it.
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

    /// Caps the content of every record the server protects from now on,
    /// handshake records and application data alike, at `len` bytes, as
    /// OpenSSL's `SSL_set_max_send_fragment` and Node's
    /// `tlsSocket.setMaxSendFragment` do. The client's `record_size_limit`
    /// (RFC 8449) lowers it further, whether it comes before or after the
    /// call. The unprotected `ServerHello` or `HelloRetryRequest` is one
    /// record, shorter than 512 bytes with the groups this crate supports.
    /// Without a call the cap is 2^14, the most a record holds (§5.1). Any
    /// room [`write_plain`](Self::write_plain) offered is withdrawn.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `len` is below 512 or above 16 384,
    /// which leaves the cap as it was.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::Connection;
    ///
    /// /// Keeps every record short enough for a link with a small MTU.
    /// fn short_records(conn: &mut Connection<'_, '_>) -> Result<(), Error> {
    ///     assert_eq!(conn.set_max_send_fragment(256), Err(Error::InvalidConfig));
    ///     conn.set_max_send_fragment(1024)
    /// }
    /// ```
    pub fn set_max_send_fragment(&mut self, len: usize) -> Result<(), Error> {
        self.link.max_send = conn::send_fragment(len)?;
        self.link.max_content =
            conn::max_content(self.link.max_send, self.link.peer_record_size_limit);
        self.link.offer = None;
        Ok(())
    }

    /// The records waiting to be sent to the network.
    ///
    /// ```
    /// use std::io::{self, Write};
    ///
    /// use torajs_tls::server::Connection;
    ///
    /// /// Hands every queued record to `sock`.
    /// fn flush(conn: &mut Connection<'_, '_>, sock: &mut impl Write) -> io::Result<()> {
    ///     while !conn.send_buf().is_empty() {
    ///         let n = sock.write(conn.send_buf())?;
    ///         if n == 0 {
    ///             return Err(io::ErrorKind::WriteZero.into());
    ///         }
    ///         conn.send_ack(n).map_err(io::Error::other)?;
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    pub fn send_buf(&self) -> &[u8] {
        self.link.send.pending()
    }

    /// `len` bytes of [`send_buf`](Self::send_buf) were sent. Records the
    /// server owes the client and could not fit before are written now.
    /// This works after a failure too, to send the alert for it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] when `len` exceeds what `send_buf` holds.
    ///
    /// [`send_buf`](Self::send_buf)'s example writes the records to a
    /// socket and acknowledges what it took.
    pub fn send_ack(&mut self, len: usize) -> Result<(), Error> {
        if len > self.link.send.pending().len() {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        self.link.send.ack(len);
        self.flush()
    }

    /// Sends a `KeyUpdate` (§4.6.3) and switches to the next key; with
    /// [`KeyUpdateRequest::Requested`], asks the client to do the same.
    /// Two calls before the first is written send one `KeyUpdate`, which
    /// asks when either did.
    ///
    /// # Errors
    ///
    /// As [`write_plain`](Self::write_plain).
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::{Connection, KeyUpdateRequest};
    ///
    /// /// Replaces the keys of both directions.
    /// fn rekey(conn: &mut Connection<'_, '_>) -> Result<(), Error> {
    ///     conn.key_update(KeyUpdateRequest::Requested)
    /// }
    /// ```
    pub fn key_update(&mut self, request: KeyUpdateRequest) -> Result<(), Error> {
        self.check_writable()?;
        self.link.offer = None;
        self.link
            .key_update
            .ask(request == KeyUpdateRequest::Requested);
        self.flush()
    }

    /// Sends `close_notify` (§6.1): the server writes nothing after it,
    /// but goes on reading until the client's own. A second call does
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes; the
    /// connection's error once it failed.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::server::Connection;
    ///
    /// /// Ends the server's side; `close_notify` then waits in `send_buf`.
    /// fn hang_up(conn: &mut Connection<'_, '_>) -> Result<(), Error> {
    ///     conn.close()?;
    ///     assert!(conn.is_closing() && !conn.send_buf().is_empty());
    ///     Ok(())
    /// }
    /// ```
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

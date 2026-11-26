//! The sending side of a [`Connection`]: application data, `KeyUpdate`
//! and `close_notify`.

use super::Connection;
use super::state::Closing;
use crate::client::ServerCertVerifier;
use crate::conn::{self, Protect};
use crate::error::Error;
use crate::record::ContentType;

/// The `request_update` field of a `KeyUpdate` (RFC 8446 §4.6.3): whether
/// the peer is asked to update its own sending key in turn.
///
/// ```
/// use torajs_tls::Error;
/// use torajs_tls::client::{Connection, KeyUpdateRequest, ServerCertVerifier};
///
/// /// Replaces the client's sending key, and the server's too when `both`.
/// fn rekey<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>, both: bool) -> Result<(), Error> {
///     let request = if both {
///         KeyUpdateRequest::Requested
///     } else {
///         KeyUpdateRequest::NotRequested
///     };
///     conn.key_update(request)
/// }
/// ```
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
    /// the client sends a `KeyUpdate` and switches to the next key. The
    /// one answering a server's request (§4.6.3) does not wait for this:
    /// it is written as the request is read, by
    /// [`recv_ack`](Self::recv_ack) or [`read_ack`](Self::read_ack), and
    /// only waits for room in the send buffer.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes and after
    /// [`close`](Self::close); the connection's error once it failed.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Queues as much of `data` as fits as application data records and
    /// /// returns how much that was; the rest waits until the network has
    /// /// taken some of `send_buf`.
    /// fn queue<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>, data: &[u8]) -> Result<usize, Error> {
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
            (Some(tx), Some(suite)) if conn::worn_out_at(tx.sequence_number(), suite.aead())
        );
        if worn {
            self.link.key_update.due.get_or_insert(false);
        }
        self.flush()?;
        let Some(tx) = self.link.tx.as_ref() else {
            return Err(Error::InvalidCall);
        };
        let (offset, overhead) = (tx.content_offset(), tx.overhead());
        let max = if self.link.key_update.due.is_some() {
            0
        } else {
            let room = self.link.send.room().len();
            room.saturating_sub(overhead).min(self.link.max_content)
        };
        if max == 0 {
            return Ok(&mut []);
        }
        self.link.offer = Some(max);
        Ok(&mut self.link.send.room()[offset..offset + max])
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
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Sends one line of a text protocol in a single record, or nothing
    /// /// when the room is too small for it.
    /// fn send_line<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>, line: &[u8]) -> Result<bool, Error> {
    ///     let room = conn.write_plain()?;
    ///     let Some(dst) = room.get_mut(..line.len() + 2) else {
    ///         return Ok(false);
    ///     };
    ///     dst[..line.len()].copy_from_slice(line);
    ///     dst[line.len()..].copy_from_slice(b"\r\n");
    ///     conn.encrypt_in_place(line.len() + 2)?;
    ///     Ok(true)
    /// }
    /// ```
    pub fn encrypt_in_place(&mut self, len: usize) -> Result<(), Error> {
        self.check_failed()?;
        if len > self.link.offer.ok_or(Error::InvalidCall)? {
            return Err(Error::InvalidCall);
        }
        self.link.offer = None;
        let tx = self.link.tx.as_mut().ok_or(Error::InvalidCall)?;
        let record = self.link.send.room();
        match tx.protect(ContentType::ApplicationData, record, len) {
            Ok(sealed) => {
                self.link.send.commit(sealed);
                Ok(())
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    /// Caps the content of every record the client protects from now on,
    /// handshake records and application data alike, at `len` bytes, as
    /// OpenSSL's `SSL_set_max_send_fragment` and Node's
    /// `tlsSocket.setMaxSendFragment` do. The server's `record_size_limit`
    /// (RFC 8449) lowers it further, whether it comes before or after the
    /// call. The unprotected `ClientHello`, and a second one after a
    /// `HelloRetryRequest`, go out as one record each whatever the cap.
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
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Keeps every record short enough for a link with a small MTU.
    /// fn short_records<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>) -> Result<(), Error> {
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
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Hands every queued record to `sock`.
    /// fn flush<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>, sock: &mut impl Write) -> io::Result<()> {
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
    /// client owes the server and could not fit before are written now.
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
    /// [`KeyUpdateRequest::Requested`], asks the server to do the same.
    /// Two calls before the first is written send one `KeyUpdate`, which
    /// asks when either did.
    ///
    /// # Errors
    ///
    /// As [`write_plain`](Self::write_plain).
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{Connection, KeyUpdateRequest, ServerCertVerifier};
    ///
    /// /// Replaces the keys of both directions, as a long-lived connection may
    /// /// do on a timer; the server answers with a `KeyUpdate` of its own.
    /// fn rekey<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>) -> Result<(), Error> {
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

    /// Sends `close_notify` (§6.1): the client writes nothing after it,
    /// but goes on reading until the server's own. A second call does
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] before the handshake completes; the
    /// connection's error once it failed.
    ///
    /// ```
    /// use torajs_tls::Error;
    /// use torajs_tls::client::{Connection, ServerCertVerifier};
    ///
    /// /// Ends the client's side; `close_notify` then waits in `send_buf`. The
    /// /// server's data can still be read until its own `close_notify`.
    /// fn hang_up<V: ServerCertVerifier>(conn: &mut Connection<'_, '_, V>) -> Result<(), Error> {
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

//! The two buffers a [`Connection`](super::Connection) borrows: received
//! bytes on one side, records to send on the other.

use core::ops::Range;

use torajs_crypto::aead::TAG_LEN;

use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN, RecordCipher, RecordHeader};

/// The receive buffer.
///
/// `buf[..hs]` holds handshake bytes waiting for the rest of their
/// message, `buf[start..end]` received bytes not processed yet, and
/// `buf[plain]` the content of an application data record not read yet;
/// `plain` lies between `hs` and `start`, and while it is not empty no
/// further record is processed.
pub(super) struct RecvBuf<'b> {
    pub(super) buf: &'b mut [u8],
    pub(super) hs: usize,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) plain: Range<usize>,
}

impl<'b> RecvBuf<'b> {
    pub(super) fn new(buf: &'b mut [u8]) -> Self {
        RecvBuf {
            buf,
            hs: 0,
            start: 0,
            end: 0,
            plain: 0..0,
        }
    }

    /// Moves the unprocessed bytes down to just after the handshake bytes.
    /// Only while no application data waits.
    pub(super) fn compact(&mut self) {
        if self.start > self.hs {
            self.buf.copy_within(self.start..self.end, self.hs);
            self.end -= self.start - self.hs;
            self.start = self.hs;
        }
    }

    /// Appends the `content` of the record ending at `record_end` to the
    /// handshake bytes and drops the record.
    pub(super) fn append_handshake(&mut self, content: Range<usize>, record_end: usize) {
        let len = content.len();
        self.buf.copy_within(content, self.hs);
        self.hs += len;
        self.start = record_end;
        self.compact();
    }

    /// Drops the record ending at `record_end`.
    pub(super) fn skip_record(&mut self, record_end: usize) {
        self.start = record_end;
        self.compact();
    }

    /// Drops the first `len` handshake bytes.
    pub(super) fn consume_handshake(&mut self, len: usize) {
        self.buf.copy_within(len..self.end, 0);
        self.hs -= len;
        self.start -= len;
        self.end -= len;
    }
}

/// The send buffer: `buf[start..end]` holds records not sent yet.
pub(super) struct SendBuf<'b> {
    buf: &'b mut [u8],
    start: usize,
    end: usize,
}

impl<'b> SendBuf<'b> {
    pub(super) fn new(buf: &'b mut [u8]) -> Self {
        SendBuf {
            buf,
            start: 0,
            end: 0,
        }
    }

    /// The records not sent yet.
    pub(super) fn pending(&self) -> &[u8] {
        &self.buf[self.start..self.end]
    }

    /// `len` bytes of the pending records were sent; `len` is at most
    /// their length.
    pub(super) fn ack(&mut self, len: usize) {
        self.start += len;
        if self.start == self.end {
            self.start = 0;
            self.end = 0;
        }
    }

    /// The free space after the pending records, which are first moved to
    /// the start of the buffer.
    pub(super) fn room(&mut self) -> &mut [u8] {
        if self.start > 0 {
            self.buf.copy_within(self.start..self.end, 0);
            self.end -= self.start;
            self.start = 0;
        }
        &mut self.buf[self.end..]
    }

    /// `len` bytes written at the start of [`room`](Self::room) are records.
    pub(super) fn commit(&mut self, len: usize) {
        self.end += len;
    }

    /// Writes one record holding `content`: protected under `tx` when
    /// given, else unprotected. `false` when the record does not fit yet.
    pub(super) fn put(
        &mut self,
        tx: Option<&mut RecordCipher>,
        content_type: ContentType,
        content: &[u8],
    ) -> Result<bool, Error> {
        let overhead = if tx.is_some() { 1 + TAG_LEN } else { 0 };
        let room = self.room();
        let Some(record) = room.get_mut(..HEADER_LEN + content.len() + overhead) else {
            return Ok(false);
        };
        record[HEADER_LEN..HEADER_LEN + content.len()].copy_from_slice(content);
        let len = match tx {
            Some(tx) => tx.seal(content_type, record, content.len(), 0)?,
            None => {
                let header = RecordHeader::new(content_type, content.len())?;
                record[..HEADER_LEN].copy_from_slice(&header.encode());
                HEADER_LEN + content.len()
            }
        };
        self.commit(len);
        Ok(true)
    }
}

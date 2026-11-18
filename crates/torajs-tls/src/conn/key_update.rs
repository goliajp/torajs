//! The endpoint's own `KeyUpdate` (RFC 8446 §4.6.3): one waiting to be
//! written, whether the peer was asked for one in return, and the record
//! that carries it.

use super::SendBuf;
use crate::client::post_handshake::KEY_UPDATE;
use crate::error::Error;
use crate::record::{ContentType, RecordCipher};

/// What the endpoint owes and asked for in `KeyUpdate`s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyUpdates {
    /// A `KeyUpdate` to send once the send buffer has room for it; `true`
    /// when it asks the peer for one.
    pub(crate) due: Option<bool>,
    /// The endpoint asked the peer to update the key it sends under, and
    /// the peer's `KeyUpdate` has not come yet.
    pub(crate) rx_requested: bool,
}

impl KeyUpdates {
    pub(crate) const fn new() -> Self {
        KeyUpdates {
            due: None,
            rx_requested: false,
        }
    }

    /// The peer's `KeyUpdate` came and its key is switched; `requested`
    /// when it asks for one in return, `open` while the endpoint may still
    /// send. A `KeyUpdate` not written yet no longer asks for another,
    /// since the peer's key is new already, and answers the request;
    /// otherwise a request gets an answer of its own, written at once
    /// when there is room. Requests that come while an answer waits for
    /// room share it. Answering every request is allowed: §4.6.3 only
    /// describes that a silent receiver of several ends up sending one,
    /// it does not require it. An answer is never larger than the
    /// request it answers, so a peer cannot use requests to make the
    /// endpoint send more than it receives.
    pub(crate) fn received(&mut self, requested: bool, open: bool) {
        self.rx_requested = false;
        if let Some(request) = self.due.as_mut() {
            *request = false;
        } else if requested && open {
            self.due = Some(false);
        }
    }

    /// The caller asks for a `KeyUpdate`, asking the peer for one when
    /// `request_peer`. Two before the first is written are one, which
    /// asks when either did.
    pub(crate) fn ask(&mut self, request_peer: bool) {
        self.due = Some(self.due.unwrap_or(false) || request_peer);
        self.rx_requested |= request_peer;
    }

    /// Writes the `KeyUpdate` that is due, under the current key `tx`,
    /// behind the records already queued under it, then switches `tx` to
    /// `next_key`. `false` while it waits for room; `true` when nothing
    /// is due any more.
    pub(crate) fn write(
        &mut self,
        send: &mut SendBuf<'_>,
        tx: &mut Option<RecordCipher>,
        next_key: impl FnOnce() -> Option<RecordCipher>,
    ) -> Result<bool, Error> {
        let Some(request) = self.due else {
            return Ok(true);
        };
        if !send.put(tx.as_mut(), ContentType::Handshake, &Self::message(request))? {
            return Ok(false);
        }
        self.due = None;
        *tx = next_key();
        Ok(true)
    }

    /// A `KeyUpdate` message; `request` asks the peer for one in return.
    pub(crate) const fn message(request: bool) -> [u8; 5] {
        [KEY_UPDATE, 0, 0, 1, request as u8]
    }
}

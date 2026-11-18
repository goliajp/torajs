//! Received records, one at a time, and the records the server owes the
//! client: a `KeyUpdate`, its `close_notify`, the alert for an error.

use core::ops::Range;

use super::handshake;
use super::state::{Link, MAX_CCS_RECEIVED, State};
use crate::alert::{Alert, AlertDescription, AlertLevel};
use crate::codec::split_handshake_message;
use crate::conn::{Closing, RecvBuf, check_partial_message, key_worn_out, message_room, no_room};
use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN, RecordHeader};
use crate::server::client_auth::sealed::Hook;

/// Processes the record at the start of the unprocessed bytes. `false`
/// when there is nothing to process: no whole record yet, application
/// data waiting to be read, or the client's `close_notify` received.
pub(super) fn step<'c>(
    state: &mut State,
    link: &mut Link<'c, '_>,
    recv: &mut RecvBuf<'_>,
    auth: &mut dyn Hook,
) -> Result<bool, Error> {
    if link.peer_closed || !recv.plain.is_empty() {
        return Ok(false);
    }
    let Some(head) = recv.buf[recv.start..recv.end].first_chunk::<HEADER_LEN>() else {
        return Ok(false);
    };
    let header = RecordHeader::parse(head)?;
    let record_end = recv.start + header.record_len();
    if record_end > recv.buf.len() {
        // the part of a handshake message before the record leaves it
        // no room, MIN_BUFFER_LEN holding any record alone
        return Err(no_room(recv.hs));
    }
    if record_end > recv.end {
        return Ok(false);
    }
    if header.content_type() == ContentType::ChangeCipherSpec {
        // not between the parts of a handshake message (§5.1)
        if recv.hs != 0 {
            return Err(Error::UnexpectedMessage);
        }
        // only from the first ClientHello up to the client's Finished (§5)
        if !state.takes_ccs() {
            return Err(Error::UnexpectedContentType);
        }
        header.check_plaintext()?;
        if recv.buf[record_end - 1] != 1 {
            return Err(Error::BadChangeCipherSpec);
        }
        if link.ccs_received == MAX_CCS_RECEIVED {
            return Err(Error::UnexpectedMessage);
        }
        link.ccs_received += 1;
        recv.skip_record(record_end);
        return Ok(true);
    }
    let Some((content_type, content)) = open(link, recv, &header, record_end)? else {
        recv.skip_record(record_end);
        return Ok(true);
    };
    request_update_if_worn(state, link);
    // other records may not come between the parts of a handshake message
    // (§5.1)
    if content_type != ContentType::Handshake && recv.hs != 0 {
        return Err(Error::UnexpectedMessage);
    }
    match content_type {
        ContentType::Handshake => {
            recv.append_handshake(content, record_end);
            handshake_messages(state, link, recv, auth)?;
        }
        ContentType::Alert => {
            let alert = Alert::parse(&recv.buf[content])?;
            recv.skip_record(record_end);
            received_alert(state, link, alert)?;
        }
        ContentType::ApplicationData if state.is_traffic() => {
            recv.start = record_end;
            if content.is_empty() {
                recv.compact();
            } else {
                recv.plain = content;
            }
        }
        // premature application data, or a type open never returns
        _ => return Err(Error::UnexpectedMessage),
    }
    Ok(true)
}

/// The content type and the range of the content of the record at
/// `recv.start`: opened in place under the client's key once there is
/// one, else checked as an unprotected record (§5.1, §5.2). `None` for a
/// 0-RTT record the server skips.
///
/// While the client may be sending 0-RTT records, a protected one comes
/// with the outer type `application_data` and cannot be read: before the
/// second `ClientHello` after a `HelloRetryRequest`, every such record is
/// skipped; under the client's handshake key, every one that fails
/// authentication, and the first that opens starts the client's second
/// flight (§4.2.10). More than `MAX_EARLY_DATA_SKIPPED` bytes skipped
/// is an `unexpected_message` (§4.6.1).
fn open(
    link: &mut Link<'_, '_>,
    recv: &mut RecvBuf<'_>,
    header: &RecordHeader,
    record_end: usize,
) -> Result<Option<(ContentType, Range<usize>)>, Error> {
    let start = recv.start;
    let early = link.skip_early.is_some()
        && recv.hs == 0
        && header.content_type() == ContentType::ApplicationData;
    let opened = match &mut link.rx {
        None if early => None,
        None => {
            header.check_plaintext()?;
            return Ok(Some((
                header.content_type(),
                start + HEADER_LEN..record_end,
            )));
        }
        Some(rx) if early => rx.try_open(&mut recv.buf[start..record_end])?,
        Some(rx) => Some(rx.open(&mut recv.buf[start..record_end])?),
    };
    let Some(opened) = opened else {
        let skipped = header.record_len() - HEADER_LEN;
        let left = link
            .skip_early
            .and_then(|left| left.checked_sub(skipped))
            .ok_or(Error::UnexpectedMessage)?;
        link.skip_early = Some(left);
        return Ok(None);
    };
    link.skip_early = None;
    let range = opened.range();
    Ok(Some((
        opened.content_type(),
        start + range.start..start + range.end,
    )))
}

/// Reads every whole handshake message received so far, then checks the
/// type and the length of the one still incomplete.
fn handshake_messages(
    state: &mut State,
    link: &mut Link<'_, '_>,
    recv: &mut RecvBuf<'_>,
    auth: &mut dyn Hook,
) -> Result<(), Error> {
    while let Some((message, _)) = split_handshake_message(&recv.buf[..recv.hs]) {
        let len = message.len();
        // checked first, so that nothing is sent in answer to the message
        if len != recv.hs && handshake::ends_record(state, message[0]) {
            return Err(Error::UnexpectedMessage);
        }
        handshake::read(state, link, auth, message)?;
        recv.consume_handshake(len);
    }
    let room = message_room(recv.buf.len(), link.rx.is_some());
    check_partial_message(
        &recv.buf[..recv.hs],
        |msg_type| handshake::takes(state, auth, msg_type),
        room,
    )
}

/// `close_notify` once the handshake is complete ends the reading side;
/// `user_canceled` is followed by a `close_notify` (§6.1); every other
/// alert, whatever its level, is an error that ends the connection (§6).
fn received_alert(state: &State, link: &mut Link<'_, '_>, alert: Alert) -> Result<(), Error> {
    match alert.description() {
        AlertDescription::CloseNotify if state.is_traffic() => {
            link.peer_closed = true;
            Ok(())
        }
        AlertDescription::UserCanceled => Ok(()),
        description => Err(Error::PeerAlert(description)),
    }
}

/// Asks the client for a new key once the one it sends under nears its
/// limit (§5.5), at most once per key.
fn request_update_if_worn(state: &State, link: &mut Link<'_, '_>) {
    let (Some(rx), Some(suite)) = (&link.rx, link.suite) else {
        return;
    };
    if state.is_traffic()
        && link.closing == Closing::Open
        && !link.key_update.rx_requested
        && key_worn_out(rx, suite.aead())
    {
        link.key_update.ask(true);
    }
}

/// Writes what the server owes, as far as the send buffer has room: the
/// alert of a failed connection, after which its write key is dropped;
/// else a `KeyUpdate` (then switches to the next key), then
/// `close_notify`.
pub(super) fn flush(state: &mut State, link: &mut Link<'_, '_>) -> Result<(), Error> {
    if let State::Failed(_) = state {
        if let Some(description) = link.alert_due {
            let alert = Alert::fatal(description).encode();
            // the connection has failed already: an alert that cannot be
            // protected is not sent
            if link.send.put(link.tx.as_mut(), ContentType::Alert, &alert) != Ok(false) {
                link.alert_due = None;
            }
        }
        // the write key is kept only for an alert still waiting for room
        if link.alert_due.is_none() {
            link.tx = None;
        }
        return Ok(());
    }
    if !state.is_traffic() {
        return Ok(());
    }
    let cpu = link.cpu;
    if !link
        .key_update
        .write(&mut link.send, &mut link.tx, || state.next_key(false, cpu))?
    {
        return Ok(());
    }
    if link.closing == Closing::Due {
        let alert = Alert::new(AlertLevel::Warning, AlertDescription::CloseNotify).encode();
        if link
            .send
            .put(link.tx.as_mut(), ContentType::Alert, &alert)?
        {
            link.closing = Closing::Sent;
        }
    }
    Ok(())
}

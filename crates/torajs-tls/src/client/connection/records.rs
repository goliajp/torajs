//! Received records, one at a time, and the records the client owes the
//! server: a `KeyUpdate`, its `close_notify`, the alert for an error.

use core::ops::Range;

use super::handshake;
use super::state::{Closing, Link, MAX_CCS_RECEIVED, State};
use crate::alert::{Alert, AlertDescription, AlertLevel};
use crate::client::ServerCertVerifier;
use crate::client::TLS12;
use crate::codec::split_handshake_message;
use crate::conn::{
    Protect, RecvBuf, check_partial_message_with, message_room_with, no_room, worn_out_at,
};
use crate::error::Error;
use crate::record::{ContentType, HEADER_LEN, RecordHeader};
use crate::registry::ProtocolVersion;

/// Processes the record at the start of the unprocessed bytes. `false`
/// when there is nothing to process: no whole record yet, application
/// data waiting to be read, or the server's `close_notify` received.
pub(super) fn step<'c, V: ServerCertVerifier>(
    state: &mut State<'c, V>,
    link: &mut Link<'c, '_>,
    recv: &mut RecvBuf<'_>,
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
        // between the parts of a handshake message (§5.1)
        if recv.hs != 0 {
            return Err(Error::UnexpectedMessage);
        }
        change_cipher_spec(state, link, &header, recv.buf[record_end - 1])?;
        recv.skip_record(record_end);
        return Ok(true);
    }
    let (content_type, content) = open(link, recv, &header, record_end)?;
    request_update_if_worn(state, link);
    // other records may not come between the parts of a handshake message
    // (§5.1)
    if content_type != ContentType::Handshake && recv.hs != 0 {
        return Err(Error::UnexpectedMessage);
    }
    match content_type {
        ContentType::Handshake => {
            recv.append_handshake(content, record_end);
            handshake_messages(state, link, recv)?;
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
/// `recv.start`: opened in place under the server's key once there is
/// one, else checked as an unprotected record (§5.1, §5.2).
fn open(
    link: &mut Link<'_, '_>,
    recv: &mut RecvBuf<'_>,
    header: &RecordHeader,
    record_end: usize,
) -> Result<(ContentType, Range<usize>), Error> {
    // once TLS 1.2 is settled every record carries its version (RFC 5246
    // §6.2.1); TLS 1.3 ignores the field (§5.1)
    let tls12 = link
        .suite
        .is_some_and(|s| s.version() == ProtocolVersion::Tls12);
    if tls12 && header.legacy_version() != TLS12 {
        return Err(Error::ProtocolVersion);
    }
    let start = recv.start;
    match &mut link.rx {
        None => {
            header.check_plaintext()?;
            Ok((header.content_type(), start + HEADER_LEN..record_end))
        }
        Some(rx) => {
            let (content_type, range) = rx.open(&mut recv.buf[start..record_end])?;
            Ok((content_type, start + range.start..start + range.end))
        }
    }
}

/// Reads every whole handshake message received so far, then checks the
/// type and the length of the one still incomplete.
fn handshake_messages<'c, V: ServerCertVerifier>(
    state: &mut State<'c, V>,
    link: &mut Link<'c, '_>,
    recv: &mut RecvBuf<'_>,
) -> Result<(), Error> {
    while let Some((message, _)) = split_handshake_message(&recv.buf[..recv.hs]) {
        let len = message.len();
        // checked first, so that nothing is sent in answer to the message
        if len != recv.hs && handshake::ends_record(state, link, message) {
            return Err(Error::UnexpectedMessage);
        }
        handshake::read(state, link, message)?;
        recv.consume_handshake(len);
    }
    let overhead = link.rx.as_ref().map_or(HEADER_LEN, Protect::overhead);
    let room = message_room_with(recv.buf.len(), overhead);
    check_partial_message_with(
        &recv.buf[..recv.hs],
        |msg_type| handshake::takes(state, msg_type),
        state.max_body_len(),
        room,
    )
}

/// A dummy `change_cipher_spec` is dropped from the first `ClientHello`
/// up to the server's `Finished`, 32 at most; any other is refused (§5).
/// In a TLS 1.2 handshake the record switches the server's protection.
fn change_cipher_spec<V: ServerCertVerifier>(
    state: &mut State<'_, V>,
    link: &mut Link<'_, '_>,
    header: &RecordHeader,
    byte: u8,
) -> Result<(), Error> {
    match state {
        #[cfg(feature = "tls12")]
        State::Flight12Sha256(flight) => {
            return super::handshake12::change_cipher_spec(flight, link, header, byte);
        }
        #[cfg(feature = "tls12")]
        State::Flight12Sha384(flight) => {
            return super::handshake12::change_cipher_spec(flight, link, header, byte);
        }
        _ => {}
    }
    if !state.is_handshaking() {
        return Err(Error::UnexpectedContentType);
    }
    header.check_plaintext()?;
    if byte != 1 {
        return Err(Error::BadChangeCipherSpec);
    }
    if link.ccs_received == MAX_CCS_RECEIVED {
        return Err(Error::UnexpectedMessage);
    }
    link.ccs_received += 1;
    Ok(())
}

/// `close_notify` once the handshake is complete ends the reading side;
/// `user_canceled` is followed by a `close_notify` (§6.1); every other
/// alert, whatever its level, is an error that ends the connection (§6).
fn received_alert<V>(
    state: &State<'_, V>,
    link: &mut Link<'_, '_>,
    alert: Alert,
) -> Result<(), Error> {
    match alert.description() {
        AlertDescription::CloseNotify if state.is_traffic() => {
            link.peer_closed = true;
            // TLS 1.2 has no half-closed connection: the client answers
            // with its own close_notify at once (RFC 5246 §7.2.1)
            if !state.has_key_update() && link.closing == Closing::Open {
                link.closing = Closing::Due;
            }
            Ok(())
        }
        AlertDescription::UserCanceled => Ok(()),
        description => Err(Error::PeerAlert(description)),
    }
}

/// Asks the server for a new key once the one it sends under nears its
/// limit (§5.5), at most once per key.
fn request_update_if_worn<V>(state: &State<'_, V>, link: &mut Link<'_, '_>) {
    let (Some(rx), Some(suite)) = (&link.rx, link.suite) else {
        return;
    };
    if state.has_key_update()
        && link.closing == Closing::Open
        && !link.key_update.rx_requested
        && worn_out_at(rx.sequence_number(), suite.aead())
    {
        link.key_update.ask(true);
    }
}

/// Writes what the client owes, as far as the send buffer has room: the
/// alert of a failed connection, behind the dummy `change_cipher_spec`
/// when that is still due, after which its write key is dropped;
/// else a `KeyUpdate` (then switches to the next key), then
/// `close_notify`.
pub(super) fn flush<V>(state: &mut State<'_, V>, link: &mut Link<'_, '_>) -> Result<(), Error> {
    if let State::Failed(_) = state {
        // in the compatibility mode the first protected record the client
        // sends follows the dummy change_cipher_spec (§D.4), an alert as
        // much as its second flight; without room for it the alert waits
        if let Some(description) = link.alert_due
            && (link.tx.is_none() || link.send_ccs_if_due().is_ok())
        {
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
        .write(&mut link.send, &mut link.tx, || state.next_client_key(cpu))?
    {
        return Ok(());
    }
    if link.tls12.no_renegotiation_due() {
        if !put_warning(link, AlertDescription::NoRenegotiation)? {
            return Ok(());
        }
        link.tls12.set_no_renegotiation_due(false);
    }
    if link.closing == Closing::Due && put_warning(link, AlertDescription::CloseNotify)? {
        link.closing = Closing::Sent;
    }
    Ok(())
}

/// Writes a warning alert under the client's key; `false` while it waits
/// for room.
#[inline]
fn put_warning(link: &mut Link<'_, '_>, description: AlertDescription) -> Result<bool, Error> {
    let alert = Alert::new(AlertLevel::Warning, description).encode();
    link.send.put(link.tx.as_mut(), ContentType::Alert, &alert)
}

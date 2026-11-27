//! The records that carry the client's answer to the server's flight.

use super::state::Link;
use crate::client::{Established, ServerCertVerifier, ServerFlight};
use crate::conn::{self, Protect};
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::ContentType;

/// Writes the client's answer to a complete server flight into the send
/// buffer, protected under the handshake traffic key.
pub(super) fn answer<'c, H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &mut ServerFlight<'c, H, V>,
    link: &mut Link<'c, '_>,
) -> Result<Established<'c, H>, Error> {
    if flight.signs() {
        return answer_in_records(flight, link);
    }
    // an empty Certificate and a Finished take at most 60 bytes, within
    // the smallest record_size_limit (RFC 8449 §4), so one record holds
    // them
    let len = flight.client_flight_len();
    let tx = link.tx.as_mut().ok_or(Error::UnexpectedMessage)?;
    let record = link
        .send
        .room()
        .get_mut(..tx.overhead() + len)
        .ok_or(Error::BufferTooSmall)?;
    let done = flight.finish(&mut record[tx.content_offset()..])?;
    let sealed = tx.protect(ContentType::Handshake, record, len)?;
    link.send.commit(sealed);
    Ok(done)
}

/// Writes the answer of a client that sends its certificate chain and a
/// `CertificateVerify`, in as many records as the server's
/// `record_size_limit` and the connection's own cap ask for.
///
/// The messages are written behind the room the records' overhead
/// takes, then each fragment is moved forward into its record and
/// protected there, so a record never reaches the bytes still to send.
fn answer_in_records<'c, H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &mut ServerFlight<'c, H, V>,
    link: &mut Link<'c, '_>,
) -> Result<Established<'c, H>, Error> {
    let max = conn::max_content(link.max_send, flight.peer_record_size_limit());
    let bound = flight.client_flight_len();
    let tx = link.tx.as_mut().ok_or(Error::UnexpectedMessage)?;
    let (overhead, offset) = (tx.overhead(), tx.content_offset());
    let gap = bound.div_ceil(max) * overhead;
    let room = link.send.room();
    let messages = room
        .get_mut(gap..gap + bound)
        .ok_or(Error::BufferTooSmall)?;
    let done = flight.finish(messages)?;
    let len = done.written_len();
    let (mut sealed, mut sent) = (0, 0);
    while sent < len {
        let n = (len - sent).min(max);
        room.copy_within(gap + sent..gap + sent + n, sealed + offset);
        let record = &mut room[sealed..sealed + overhead + n];
        sealed += tx.protect(ContentType::Handshake, record, n)?;
        sent += n;
    }
    link.send.commit(sealed);
    Ok(done)
}

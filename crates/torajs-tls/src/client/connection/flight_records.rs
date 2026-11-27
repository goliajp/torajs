//! The records that carry the client's answer to the server's flight.

use super::state::Link;
use crate::client::{Established, ServerCertVerifier, ServerFlight};
use crate::conn::Protect;
use crate::error::Error;
use crate::key_schedule::HashAlgorithm;
use crate::record::ContentType;

/// Writes the client's answer to a complete server flight into the send
/// buffer, protected under the handshake traffic key.
pub(super) fn answer<'c, H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &mut ServerFlight<'c, H, V>,
    link: &mut Link<'c, '_>,
) -> Result<Established<'c, H>, Error> {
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

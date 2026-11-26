//! Messages after the handshake whose header has come and whose body has
//! not: a type the client does not take is refused at once, as it is
//! once whole, and a message past the receive buffer at its header; a
//! message taken may span records, which wait behind unread data.

extern crate std;

use super::*;

/// Every type RFC 8446 §4 lists, `compressed_certificate` (RFC 8879),
/// `message_hash`, and types no RFC defines.
const TYPES: [u8; 27] = [
    0, 1, 2, 3, 4, 5, 6, 8, 11, 12, 13, 14, 15, 16, 17, 20, 21, 22, 23, 24, 25, 42, 66, 128, 200,
    254, 255,
];

/// `new_session_ticket` and `key_update`.
const TAKEN: [u8; 2] = [4, 24];

#[test]
fn a_whole_message_of_a_type_not_taken_is_unexpected() {
    for t in TYPES.into_iter().filter(|t| !TAKEN.contains(t)) {
        for len in [0u8, 40] {
            let mut message = std::vec![t, 0, 0, len];
            message.resize(4 + usize::from(len), 0);
            let mut peer = Peer::new();
            fails(&peer.seal(HS, &message), Error::UnexpectedMessage);
        }
    }
}

/// The header of a handshake message of `msg_type` and `len` bytes.
fn head(msg_type: u8, len: usize) -> [u8; 4] {
    [msg_type, (len >> 16) as u8, (len >> 8) as u8, len as u8]
}

#[test]
fn a_header_of_a_type_not_taken_is_unexpected_at_once() {
    for t in TYPES {
        if TAKEN.contains(&t) {
            let (mut r, mut s) = buffers();
            let mut c = connected(&mut r, &mut s);
            let mut peer = Peer::new();
            feed(&mut c, &peer.seal(HS, &head(t, 1))).unwrap();
            assert_eq!(c.error(), None);
            assert!(drain(&mut c).is_empty());
            continue;
        }
        for len in [1, (1 << 24) - 1] {
            let mut peer = Peer::new();
            fails(&peer.seal(HS, &head(t, len)), Error::UnexpectedMessage);
        }
    }
}

#[test]
fn a_ticket_past_the_receive_buffer_is_refused_at_its_header() {
    // MIN_BUFFER_LEN less a record's header, content type and tag
    let room = MIN_BUFFER_LEN - 22;
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    feed(&mut c, &peer.seal(HS, &head(4, room - 4))).unwrap();
    assert_eq!(c.error(), None);
    // the alert goes out under the client's application traffic key
    for len in [room - 3, 20_000] {
        let mut peer = Peer::new();
        fails(
            &peer.seal(HS, &head(4, len)),
            Error::HandshakeMessageTooLarge,
        );
    }
}

#[test]
fn a_message_may_span_records_and_waits_for_unread_data() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let ticket = [4, 0, 0, 14, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0x7e, 0, 0];
    let mut bytes = peer.seal(APP, b"first");
    bytes.extend(peer.seal(HS, &ticket[..6]));
    bytes.extend(peer.seal(HS, &ticket[6..]));
    bytes.extend(peer.seal(HS, &[24, 0, 0, 1, 0]));
    // the records after the data wait for it to be read, a byte at a time
    for b in &bytes {
        feed(&mut c, &[*b]).unwrap();
    }
    assert_eq!(c.read_plain(), b"first");
    c.read_ack(2).unwrap();
    assert_eq!(c.read_plain(), b"rst");
    assert_eq!(c.read_ack(4), Err(Error::InvalidCall));
    c.read_ack(3).unwrap();
    // the ticket was dropped and the KeyUpdate taken
    peer.next_tx();
    feed(&mut c, &peer.seal(APP, b"z")).unwrap();
    assert_eq!(read_all(&mut c), b"z");
}

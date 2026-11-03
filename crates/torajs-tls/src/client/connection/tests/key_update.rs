//! `KeyUpdate` both ways: on request, before a key wears out, and when
//! the send buffer is full.

extern crate std;

use super::*;

#[test]
fn a_key_update_switches_the_servers_key_and_is_answered_when_asked() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    // not asked: the server's next record is under its next key
    feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 0])).unwrap();
    peer.next_tx();
    assert!(c.send_buf().is_empty());
    feed(&mut c, &peer.seal(APP, b"a")).unwrap();
    assert_eq!(read_all(&mut c), b"a");

    // asked twice, in separate reads, before the client writes: nothing
    // goes out until then, and one KeyUpdate answers both (§4.6.3)
    for _ in 0..2 {
        feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 1])).unwrap();
        peer.next_tx();
        assert!(c.send_buf().is_empty());
    }
    write(&mut c, b"b");
    let out = drain(&mut c);
    let mut first = peer.open_all(&out[..27]);
    peer.next_rx();
    first.extend(peer.open_all(&out[27..]));
    assert_eq!(
        first,
        [(HS, std::vec![24, 0, 0, 1, 0]), (APP, b"b".to_vec())]
    );
}

#[test]
fn the_client_updates_its_key_on_request() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    c.key_update(KeyUpdateRequest::NotRequested).unwrap();
    c.key_update(KeyUpdateRequest::Requested).unwrap();
    write(&mut c, b"x");
    let out = drain(&mut c);
    assert_eq!(peer.open_all(&out[..27]), [(HS, std::vec![24, 0, 0, 1, 0])]);
    peer.next_rx();
    assert_eq!(
        peer.open_all(&out[27..54]),
        [(HS, std::vec![24, 0, 0, 1, 1])]
    );
    peer.next_rx();
    assert_eq!(peer.open_all(&out[54..]), [(APP, b"x".to_vec())]);
    assert!(c.link.rx_update_requested);
    // the server's answer clears the request
    feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 0])).unwrap();
    assert!(!c.link.rx_update_requested);
}

#[test]
fn a_worn_out_key_is_replaced_before_the_next_record() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let last = (1 << 24) - 1;
    c.link.tx.as_mut().unwrap().set_sequence_number(last - 1);
    write(&mut c, b"a");
    // record 2^24 - 2 is data; record 2^24 - 1, the last, is the update
    peer.rx.set_sequence_number(last - 1);
    write(&mut c, b"b");
    let out = drain(&mut c);
    let mut seen = peer.open_all(&out[..23]);
    seen.extend(peer.open_all(&out[23..50]));
    peer.next_rx();
    seen.extend(peer.open_all(&out[50..]));
    let expected = [
        (APP, b"a".to_vec()),
        (HS, std::vec![24, 0, 0, 1, 0]),
        (APP, b"b".to_vec()),
    ];
    assert_eq!(seen, expected);
    assert_eq!(c.link.tx.as_ref().unwrap().sequence_number(), 1);
}

#[test]
fn a_server_key_near_its_limit_is_asked_to_change() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let last = (1 << 24) - 1;
    c.link.rx.as_mut().unwrap().set_sequence_number(last - 1);
    peer.tx.set_sequence_number(last - 1);
    feed(&mut c, &peer.seal(APP, b"a")).unwrap();
    let out = drain(&mut c);
    assert_eq!(peer.open_all(&out), [(HS, std::vec![24, 0, 0, 1, 1])]);
    assert!(c.link.rx_update_requested);
}

/// Fills the send buffer so that nothing more fits until it is sent.
fn fill(c: &mut Conn<'_>) {
    write(c, &[1; 1 << 14]);
    let rest = c.write_plain().unwrap().len();
    write(c, &std::vec![2; rest]);
}

#[test]
fn a_servers_key_update_takes_back_a_pending_request() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    fill(&mut c);
    c.key_update(KeyUpdateRequest::Requested).unwrap();
    // the server updates and asks before the client's request went out:
    // the client's one KeyUpdate answers and asks for nothing (§4.6.3)
    feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 1])).unwrap();
    peer.next_tx();
    assert!(!c.link.rx_update_requested);
    let data = drain(&mut c);
    assert_eq!(peer.open_all(&data).len(), 2);
    let update = drain(&mut c);
    assert_eq!(peer.open_all(&update), [(HS, std::vec![24, 0, 0, 1, 0])]);
    feed(&mut c, &peer.seal(APP, b"z")).unwrap();
    assert_eq!(read_all(&mut c), b"z");
}

#[test]
fn a_servers_key_update_on_its_worn_out_key_is_not_asked_again() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let last = (1 << 24) - 1;
    c.link.rx.as_mut().unwrap().set_sequence_number(last - 1);
    peer.tx.set_sequence_number(last - 1);
    // the record wears the server's key out, and holds its KeyUpdate
    feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 1])).unwrap();
    peer.next_tx();
    assert!(!c.link.rx_update_requested);
    let out = drain(&mut c);
    assert_eq!(peer.open_all(&out), [(HS, std::vec![24, 0, 0, 1, 0])]);
    feed(&mut c, &peer.seal(APP, b"z")).unwrap();
    assert_eq!(read_all(&mut c), b"z");
}

#[test]
fn updates_asked_for_while_the_buffer_is_full_go_out_as_one() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    fill(&mut c);
    c.key_update(KeyUpdateRequest::NotRequested).unwrap();
    c.key_update(KeyUpdateRequest::Requested).unwrap();
    // the update waits for room, and data waits for the update
    assert!(c.write_plain().unwrap().is_empty());
    assert_eq!(c.encrypt_in_place(0), Err(Error::InvalidCall));
    let data = c.send_buf().to_vec();
    assert_eq!(data.len(), MIN_BUFFER_LEN);
    c.send_ack(data.len()).unwrap();
    let update = drain(&mut c);
    assert_eq!(peer.open_all(&data).len(), 2);
    assert_eq!(peer.open_all(&update), [(HS, std::vec![24, 0, 0, 1, 1])]);
}

//! `KeyUpdate` both ways: on request, answered at once, before a key
//! wears out, and when the send buffer is full.

extern crate std;

use super::*;

const ANSWER: [u8; 5] = [24, 0, 0, 1, 0];
const REQUEST: [u8; 5] = [24, 0, 0, 1, 1];

#[test]
fn a_key_update_switches_the_servers_key_and_is_answered_at_once() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    // not asked: the server's next record is under its next key
    feed(&mut c, &peer.seal(HS, &ANSWER)).unwrap();
    peer.next_tx();
    assert!(c.send_buf().is_empty());
    feed(&mut c, &peer.seal(APP, b"a")).unwrap();
    assert_eq!(read_all(&mut c), b"a");

    // asked, by a client that only reads: the answer is in send_buf
    // before the client writes anything, the last record under the old
    // key, and data follows under the next one
    feed(&mut c, &peer.seal(HS, &REQUEST)).unwrap();
    peer.next_tx();
    assert_eq!(peer.open_all(&drain(&mut c)), [(HS, ANSWER.to_vec())]);
    peer.next_rx();
    write(&mut c, b"b");
    assert_eq!(peer.open_all(&drain(&mut c)), [(APP, b"b".to_vec())]);
}

#[test]
fn requests_read_at_once_are_answered_one_by_one() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    let mut bytes = Vec::new();
    for _ in 0..32 {
        bytes.extend(peer.seal(HS, &REQUEST));
        peer.next_tx();
    }
    feed(&mut c, &bytes).unwrap();
    let out = drain(&mut c);
    assert_eq!(out.len(), 32 * 27);
    for answer in out.chunks(27) {
        assert_eq!(peer.open_all(answer), [(HS, ANSWER.to_vec())]);
        peer.next_rx();
    }
    write(&mut c, b"c");
    assert_eq!(peer.open_all(&drain(&mut c)), [(APP, b"c".to_vec())]);
}

#[test]
fn requests_while_the_buffer_is_full_share_one_answer() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    fill(&mut c);
    for _ in 0..32 {
        feed(&mut c, &peer.seal(HS, &REQUEST)).unwrap();
        peer.next_tx();
    }
    // the answer waits for room, and data waits for the answer
    assert!(c.write_plain().unwrap().is_empty());
    assert_eq!(c.encrypt_in_place(0), Err(Error::InvalidCall));
    let data = c.send_buf().to_vec();
    assert_eq!(data.len(), MIN_BUFFER_LEN);
    c.send_ack(data.len()).unwrap();
    let answer = drain(&mut c);
    // the queued data and the answer are under the key the data was
    // queued under, the data after them under the next one
    assert_eq!(peer.open_all(&data).len(), 2);
    assert_eq!(peer.open_all(&answer), [(HS, ANSWER.to_vec())]);
    peer.next_rx();
    write(&mut c, b"d");
    assert_eq!(peer.open_all(&drain(&mut c)), [(APP, b"d".to_vec())]);
}

#[test]
fn requests_crossing_each_other_end_with_one_answer_each() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    c.key_update(KeyUpdateRequest::Requested).unwrap();
    let request = drain(&mut c);
    // the server asked before it saw the client's request
    feed(&mut c, &peer.seal(HS, &REQUEST)).unwrap();
    peer.next_tx();
    assert!(!c.link.key_update.rx_requested);
    let answer = drain(&mut c);
    assert_eq!(peer.open_all(&request), [(HS, REQUEST.to_vec())]);
    peer.next_rx();
    assert_eq!(peer.open_all(&answer), [(HS, ANSWER.to_vec())]);
    peer.next_rx();
    // the server's answer to the client's request asks for nothing more
    feed(&mut c, &peer.seal(HS, &ANSWER)).unwrap();
    peer.next_tx();
    assert!(c.send_buf().is_empty());
    feed(&mut c, &peer.seal(APP, b"s")).unwrap();
    assert_eq!(read_all(&mut c), b"s");
    write(&mut c, b"c");
    assert_eq!(peer.open_all(&drain(&mut c)), [(APP, b"c".to_vec())]);
}

#[test]
fn an_answer_follows_a_record_half_sent() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    write(&mut c, b"half record");
    let mut wire = c.send_buf()[..10].to_vec();
    c.send_ack(10).unwrap();
    feed(&mut c, &peer.seal(HS, &REQUEST)).unwrap();
    peer.next_tx();
    wire.extend(drain(&mut c));
    write(&mut c, b"e");
    let after = drain(&mut c);
    assert_eq!(
        peer.open_all(&wire),
        [(APP, b"half record".to_vec()), (HS, ANSWER.to_vec())]
    );
    peer.next_rx();
    assert_eq!(peer.open_all(&after), [(APP, b"e".to_vec())]);
}

#[test]
fn answers_to_a_peer_that_does_not_read_stay_within_the_buffer() {
    let (mut r, mut s) = buffers();
    let mut c = connected(&mut r, &mut s);
    let mut peer = Peer::new();
    for _ in 0..1000 {
        feed(&mut c, &peer.seal(HS, &REQUEST)).unwrap();
        peer.next_tx();
        assert!(c.send_buf().len() <= MIN_BUFFER_LEN);
    }
    // as many answers as fitted, then one for all the later requests
    let out = drain(&mut c);
    assert_eq!(out.len(), MIN_BUFFER_LEN / 27 * 27);
    let last = drain(&mut c);
    assert_eq!(last.len(), 27);
    for answer in out.chunks(27).chain([&last[..]]) {
        assert_eq!(peer.open_all(answer), [(HS, ANSWER.to_vec())]);
        peer.next_rx();
    }
    write(&mut c, b"f");
    assert_eq!(peer.open_all(&drain(&mut c)), [(APP, b"f".to_vec())]);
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
    assert!(c.link.key_update.rx_requested);
    // the server's answer clears the request
    feed(&mut c, &peer.seal(HS, &[24, 0, 0, 1, 0])).unwrap();
    assert!(!c.link.key_update.rx_requested);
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
    assert!(c.link.key_update.rx_requested);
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
    assert!(!c.link.key_update.rx_requested);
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
    assert!(!c.link.key_update.rx_requested);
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

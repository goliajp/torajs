//! The server's answers to the client's `KeyUpdate` requests, against
//! this crate's client, in memory: written as each request is read, one
//! for all the requests that come while an answer waits for room, under
//! the key the records before them were queued under.

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;

use conn::{drain, read_all};
use server::{
    Buffers, Client, Kind, Server, client_config, drain_server, feed_server, pump, server_config,
    server_read, server_write,
};
use torajs_tls::Error;
use torajs_tls::client::KeyUpdateRequest;
use torajs_tls::server::RECOMMENDED_BUFFER_LEN;

/// What protection adds to a record's content: header, content type
/// and tag.
const OVERHEAD: usize = 5 + 1 + 16;

/// The length of a protected `KeyUpdate` record.
const UPDATE_LEN: usize = OVERHEAD + 5;

/// The length of each record in `bytes`.
fn records(bytes: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let len = 5 + usize::from(u16::from_be_bytes([rest[3], rest[4]]));
        out.push(len);
        rest = &rest[len..];
    }
    out
}

/// Hands `bytes` from the server to the client as it has room, and
/// returns the application data the client read.
fn to_client(c: &mut Client<'_>, mut bytes: &[u8]) -> Vec<u8> {
    let mut got = Vec::new();
    while !bytes.is_empty() {
        let n = c.recv_buf().len().min(bytes.len());
        assert!(n > 0);
        c.recv_buf()[..n].copy_from_slice(&bytes[..n]);
        c.recv_ack(n).unwrap();
        bytes = &bytes[n..];
        got.extend(read_all(c));
    }
    got
}

/// One `KeyUpdate` from the client that asks for the server's.
fn request(c: &mut Client<'_>) -> Vec<u8> {
    c.key_update(KeyUpdateRequest::Requested).unwrap();
    drain(c)
}

/// The server's answer has reached the client when its next data,
/// under the key after the answer, reads back.
fn data_follows(c: &mut Client<'_>, s: &mut Server<'_>) {
    server_write(s, b"after");
    assert_eq!(to_client(c, &drain_server(s)), b"after");
    assert!(c.send_buf().is_empty());
}

#[test]
fn a_server_that_only_reads_answers_at_once() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    let bytes = request(&mut c);
    feed_server(&mut s, &bytes).unwrap();
    let answer = drain_server(&mut s);
    assert_eq!(records(&answer), [UPDATE_LEN]);
    assert_eq!(to_client(&mut c, &answer), b"");
    data_follows(&mut c, &mut s);
}

#[test]
fn requests_read_at_once_are_answered_one_by_one() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    let bytes: Vec<u8> = (0..32).flat_map(|_| request(&mut c)).collect();
    feed_server(&mut s, &bytes).unwrap();
    let answers = drain_server(&mut s);
    assert_eq!(records(&answers), [UPDATE_LEN; 32]);
    assert_eq!(to_client(&mut c, &answers), b"");
    data_follows(&mut c, &mut s);
}

/// Queues application data until the server's send buffer has no room.
fn fill(s: &mut Server<'_>) {
    loop {
        let room = s.write_plain().unwrap();
        if room.is_empty() {
            return;
        }
        let n = room.len();
        room.fill(7);
        s.encrypt_in_place(n).unwrap();
    }
}

#[test]
fn requests_while_the_buffer_is_full_share_one_answer() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    fill(&mut s);
    let queued = s.send_buf().len();
    for _ in 0..32 {
        let bytes = request(&mut c);
        feed_server(&mut s, &bytes).unwrap();
    }
    // the answer waits for room, and data waits for the answer
    assert_eq!(s.send_buf().len(), queued);
    assert!(s.write_plain().unwrap().is_empty());
    assert_eq!(s.encrypt_in_place(0), Err(Error::InvalidCall));
    let data = drain_server(&mut s);
    let answer = drain_server(&mut s);
    assert_eq!(records(&answer), [UPDATE_LEN]);
    // the client reads the queued data and the answer under the key
    // they were queued under, the data after them under the next one
    assert_eq!(
        to_client(&mut c, &data),
        vec![7; data.len() - records(&data).len() * OVERHEAD]
    );
    assert_eq!(to_client(&mut c, &answer), b"");
    data_follows(&mut c, &mut s);
}

#[test]
fn requests_crossing_each_other_end_with_one_answer_each() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    let client_request = request(&mut c);
    s.key_update(KeyUpdateRequest::Requested).unwrap();
    let server_request = drain_server(&mut s);
    feed_server(&mut s, &client_request).unwrap();
    let server_answer = drain_server(&mut s);
    assert_eq!(records(&server_answer), [UPDATE_LEN]);
    to_client(&mut c, &server_request);
    let client_answer = drain(&mut c);
    assert_eq!(records(&client_answer), [UPDATE_LEN]);
    // each answer asks for nothing, so neither side sends a third
    to_client(&mut c, &server_answer);
    assert!(c.send_buf().is_empty());
    feed_server(&mut s, &client_answer).unwrap();
    assert!(s.send_buf().is_empty());
    data_follows(&mut c, &mut s);
    conn::write(&mut c, b"to the server");
    pump(&mut c, &mut s).unwrap();
    assert_eq!(server_read(&mut s), b"to the server");
}

#[test]
fn an_answer_follows_a_record_half_sent() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    server_write(&mut s, b"half record");
    let mut wire = s.send_buf()[..10].to_vec();
    s.send_ack(10).unwrap();
    let bytes = request(&mut c);
    feed_server(&mut s, &bytes).unwrap();
    wire.extend(drain_server(&mut s));
    assert_eq!(records(&wire), [OVERHEAD + 11, UPDATE_LEN]);
    assert_eq!(to_client(&mut c, &wire), b"half record");
    data_follows(&mut c, &mut s);
}

#[test]
fn answers_to_a_client_that_does_not_read_stay_within_the_buffer() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    for _ in 0..2000 {
        let bytes = request(&mut c);
        feed_server(&mut s, &bytes).unwrap();
        assert!(s.send_buf().len() <= RECOMMENDED_BUFFER_LEN);
    }
    // as many answers as fitted, then one for all the later requests
    let answers = drain_server(&mut s);
    assert_eq!(
        answers.len(),
        RECOMMENDED_BUFFER_LEN / UPDATE_LEN * UPDATE_LEN
    );
    let last = drain_server(&mut s);
    assert_eq!(records(&last), [UPDATE_LEN]);
    assert_eq!(to_client(&mut c, &answers), b"");
    assert_eq!(to_client(&mut c, &last), b"");
    data_follows(&mut c, &mut s);
}

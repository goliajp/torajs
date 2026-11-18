//! `set_max_send_fragment` on both sides: every record protected after
//! the call holds at most the cap, the server's flight packed into full
//! records but its last; a cap outside [512, 2^14] is refused and leaves
//! the cap as it was; a connection that never calls it, or calls it with
//! 2^14, sends the same bytes.

#[path = "common/server.rs"]
mod server;

use server::{
    Buffers, Client, Kind, Server, client_config, pump, server_config, server_read, server_write,
};
use torajs_tls::Error;

/// What a protected record adds to its content: the content type byte
/// and the tag.
const OVERHEAD: usize = 1 + 16;

/// Splits `bytes` into records: their content types and fragment lengths.
fn records(mut bytes: &[u8]) -> Vec<(u8, usize)> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let len = usize::from(u16::from_be_bytes([bytes[3], bytes[4]]));
        out.push((bytes[0], len));
        bytes = &bytes[5 + len..];
    }
    out
}

/// Moves bytes both ways until neither side has any; returns what the
/// server sent.
fn exchange(c: &mut Client<'_>, s: &mut Server<'_>) -> Vec<u8> {
    let mut sent = Vec::new();
    loop {
        let mut moved = false;
        while !c.send_buf().is_empty() {
            let n = c.send_buf().len().min(s.recv_buf().len());
            let bytes = c.send_buf()[..n].to_vec();
            c.send_ack(n).unwrap();
            s.recv_buf()[..n].copy_from_slice(&bytes);
            s.recv_ack(n).unwrap();
            moved = true;
        }
        while !s.send_buf().is_empty() {
            let n = s.send_buf().len().min(c.recv_buf().len());
            let bytes = s.send_buf()[..n].to_vec();
            s.send_ack(n).unwrap();
            sent.extend_from_slice(&bytes);
            c.recv_buf()[..n].copy_from_slice(&bytes);
            c.recv_ack(n).unwrap();
            moved = true;
        }
        if !moved {
            return sent;
        }
    }
}

fn client_read(c: &mut Client<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    while !c.read_plain().is_empty() {
        let data = c.read_plain().to_vec();
        c.read_ack(data.len()).unwrap();
        out.extend(data);
    }
    out
}

fn client_write(c: &mut Client<'_>, mut data: &[u8]) {
    while !data.is_empty() {
        let room = c.write_plain().unwrap();
        let n = room.len().min(data.len());
        room[..n].copy_from_slice(&data[..n]);
        c.encrypt_in_place(n).unwrap();
        data = &data[n..];
    }
}

fn data(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

/// The content lengths of the protected records of the server's first
/// flight, after its unprotected `ServerHello` and dummy
/// `change_cipher_spec`.
fn protected_flight(out: &[u8]) -> Vec<usize> {
    let all = records(out);
    assert_eq!(all[0].0, 22, "ServerHello");
    assert_eq!(all[1], (20, 1), "change_cipher_spec");
    all[2..]
        .iter()
        .map(|&(content_type, len)| {
            assert_eq!(content_type, 23);
            len - OVERHEAD
        })
        .collect()
}

#[test]
fn server_records_hold_at_most_the_cap_and_the_flight_is_packed() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::Rsa));
    s.set_max_send_fragment(512).unwrap();
    let flight = protected_flight(&exchange(&mut c, &mut s));
    assert!(!c.is_handshaking() && !s.is_handshaking());
    let (last, full) = flight.split_last().unwrap();
    assert!(!full.is_empty(), "the flight spans several records");
    assert!(full.iter().all(|&len| len == 512), "{flight:?}");
    assert!((1..=512).contains(last));

    assert_eq!(s.write_plain().unwrap().len(), 512);
    let sent = data(1024);
    server_write(&mut s, &sent);
    let out = exchange(&mut c, &mut s);
    assert_eq!(records(&out), [(23, 512 + OVERHEAD), (23, 512 + OVERHEAD)]);
    assert_eq!(client_read(&mut c), sent);
}

#[test]
fn without_a_cap_the_flight_is_one_record() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::Rsa));
    let flight = protected_flight(&exchange(&mut c, &mut s));
    assert_eq!(flight.len(), 1);
    assert!(flight[0] > 512);
}

#[test]
fn client_records_hold_at_most_a_cap_set_after_the_handshake() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    assert!(!c.is_handshaking());
    c.set_max_send_fragment(600).unwrap();
    assert_eq!(c.write_plain().unwrap().len(), 600);
    let sent = data(1024);
    client_write(&mut c, &sent);
    let out = c.send_buf().to_vec();
    assert_eq!(records(&out), [(23, 600 + OVERHEAD), (23, 424 + OVERHEAD)]);
    pump(&mut c, &mut s).unwrap();
    assert_eq!(server_read(&mut s), sent);
}

#[test]
fn a_cap_out_of_range_is_refused_and_the_cap_stays() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    for len in [0, 511, 16385, usize::MAX] {
        assert_eq!(s.set_max_send_fragment(len), Err(Error::InvalidConfig));
        assert_eq!(c.set_max_send_fragment(len), Err(Error::InvalidConfig));
    }
    s.set_max_send_fragment(16384).unwrap();
    s.set_max_send_fragment(512).unwrap();
    assert_eq!(s.set_max_send_fragment(511), Err(Error::InvalidConfig));
    pump(&mut c, &mut s).unwrap();
    assert_eq!(s.write_plain().unwrap().len(), 512);
}

#[test]
fn a_room_offered_before_the_call_is_withdrawn() {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client_config(), server_config(Kind::P256));
    pump(&mut c, &mut s).unwrap();
    assert_eq!(s.write_plain().unwrap().len(), 1 << 14);
    s.set_max_send_fragment(512).unwrap();
    assert_eq!(s.encrypt_in_place(1), Err(Error::InvalidCall));
}

#[test]
fn the_default_cap_sends_the_same_bytes() {
    let run = |cap: Option<usize>| {
        let mut b = Buffers::new();
        let (mut c, mut s) = b.connect(client_config(), server_config(Kind::Rsa));
        if let Some(cap) = cap {
            s.set_max_send_fragment(cap).unwrap();
            c.set_max_send_fragment(cap).unwrap();
        }
        let mut out = exchange(&mut c, &mut s);
        let data = data(20_000);
        server_write(&mut s, &data);
        out.extend(exchange(&mut c, &mut s));
        let mut sent = &data[..];
        while !sent.is_empty() {
            let room = c.write_plain().unwrap();
            if room.is_empty() {
                out.extend(c.send_buf());
                c.send_ack(c.send_buf().len()).unwrap();
                continue;
            }
            let n = room.len().min(sent.len());
            room[..n].copy_from_slice(&sent[..n]);
            c.encrypt_in_place(n).unwrap();
            sent = &sent[n..];
        }
        out.extend(c.send_buf());
        out
    };
    assert_eq!(run(None), run(Some(1 << 14)));
}

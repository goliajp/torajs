//! TLS 1.2 handshakes captured against OpenSSL's `s_server` and Go's
//! `crypto/tls`, replayed: with the recorder's entropy the client must
//! send the recorded bytes again, byte for byte, whatever the records
//! and pieces the server's bytes come in.
#![cfg(feature = "tls12")]

#[path = "common/capture12.rs"]
mod capture12;
mod common;
#[path = "common/conn.rs"]
mod conn;

use capture12::{Buffers, CAPTURES, Capture, anchors, client, client_with, first_flight};
use common::hex;
use conn::{drain, feed, feed_in, plain_record, read_all, write};
use torajs_tls::client::Connection;
use torajs_tls::torajs_x509::Verifier;
use torajs_tls::{Credential, Error, ProtocolVersion, SigningKey};

type Client<'a, 'b> = Connection<'a, 'b, Verifier<'a>>;

/// Replays `capture` with the server's handshake bytes given by
/// `server_handshake` in pieces of `chunk` bytes.
fn replay(capture: &Capture, server_handshake: &[u8], chunk: usize) {
    let anchors = anchors();
    let mut buffers = Buffers::new();
    let mut c = client(&anchors, &mut buffers);
    let mut sent = drain(&mut c);
    feed_in(&mut c, server_handshake, chunk).unwrap_or_else(|e| panic!("{}: {e:?}", capture.name));
    sent.extend(drain(&mut c));
    assert_eq!(sent, hex(capture.client_handshake), "{}", capture.name);
    assert!(!c.is_handshaking());
    assert_eq!(c.protocol_version(), Some(ProtocolVersion::Tls12));
    assert_eq!(c.cipher_suite().unwrap().to_string(), capture.suite);
    assert_eq!(c.key_exchange_group().unwrap().to_string(), capture.group);
    assert_eq!(
        c.peer_signature_scheme().unwrap().to_string(),
        capture.scheme
    );
    rest(capture, &mut c, chunk);
}

/// The request, the response, and the closure, as recorded.
fn rest(capture: &Capture, c: &mut Client<'_, '_>, chunk: usize) {
    write(c, &hex(capture.request));
    let mut sent = drain(c);
    let server = hex(capture.server_rest);
    let mut response = Vec::new();
    for piece in server.chunks(chunk) {
        c.recv_buf()[..piece.len()].copy_from_slice(piece);
        c.recv_ack(piece.len()).unwrap();
        response.extend(read_all(c));
        sent.extend(drain(c));
    }
    assert_eq!(response, hex(capture.response), "{}", capture.name);
    assert!(c.peer_closed());
    // the client answered close_notify on its own
    assert_eq!(sent, hex(capture.client_rest), "{}", capture.name);
}

#[test]
fn captured_handshakes_replay_byte_for_byte() {
    for capture in CAPTURES {
        replay(capture, &hex(capture.server_handshake), usize::MAX);
    }
}

#[test]
fn captured_handshakes_replay_one_byte_at_a_time() {
    for capture in CAPTURES {
        replay(capture, &hex(capture.server_handshake), 1);
    }
}

#[test]
fn captured_handshakes_replay_cut_inside_records() {
    for capture in CAPTURES {
        for chunk in [7, 100, 1000] {
            replay(capture, &hex(capture.server_handshake), chunk);
        }
    }
}

#[test]
fn a_credential_changes_nothing_in_tls12() {
    let key = SigningKey::from_pkcs8_der(include_bytes!("data/client/p256.key.der")).unwrap();
    let chain: [&[u8]; 1] = [include_bytes!("data/client/p256.crt.der")];
    let credential = Credential::new(&chain, &key).unwrap();
    for capture in CAPTURES {
        let anchors = anchors();
        let mut buffers = Buffers::new();
        let mut c = client_with(Some(credential), &anchors, &mut buffers);
        let mut sent = drain(&mut c);
        feed(&mut c, &hex(capture.server_handshake)).unwrap();
        sent.extend(drain(&mut c));
        assert_eq!(sent, hex(capture.client_handshake), "{}", capture.name);
        assert_eq!(c.protocol_version(), Some(ProtocolVersion::Tls12));
        assert_eq!(c.local_signature_scheme(), None);
    }
}

#[test]
fn the_first_flight_may_come_in_one_record_or_one_record_per_message() {
    for capture in CAPTURES {
        let (messages, rest) = first_flight(capture);
        let mut one = plain_record(22, &messages.concat());
        one.extend_from_slice(&rest);
        replay(capture, &one, usize::MAX);
        let mut each: Vec<u8> = messages.iter().flat_map(|m| plain_record(22, m)).collect();
        each.extend_from_slice(&rest);
        replay(capture, &each, usize::MAX);
    }
}

/// Feeds the server's first flight, changed by `change`, and returns the
/// error and the alert the client sent.
fn refused(capture: &Capture, change: impl Fn(&mut Vec<Vec<u8>>)) -> (Error, Vec<u8>) {
    let (mut messages, _) = first_flight(capture);
    change(&mut messages);
    let anchors = anchors();
    let mut buffers = Buffers::new();
    let mut c = client(&anchors, &mut buffers);
    drain(&mut c);
    let error = feed(&mut c, &plain_record(22, &messages.concat())).unwrap_err();
    (error, drain(&mut c))
}

fn alert(description: u8) -> Vec<u8> {
    vec![21, 3, 3, 0, 2, 2, description]
}

/// The `ServerHello` with extension `ty` removed.
fn without_extension(server_hello: &mut Vec<u8>, ty: u16) {
    let (head, exts) = common::split(server_hello);
    let kept: Vec<_> = exts.into_iter().filter(|(t, _)| *t != ty).collect();
    *server_hello = common::join_typed(2, &head, &kept);
}

#[test]
fn a_server_without_extended_master_secret_is_refused() {
    for capture in CAPTURES {
        let (error, sent) = refused(capture, |m| without_extension(&mut m[0], 23));
        assert_eq!(
            error,
            Error::ExtendedMasterSecretRequired,
            "{}",
            capture.name
        );
        assert_eq!(sent, alert(40));
    }
}

#[test]
fn a_server_without_renegotiation_info_is_taken() {
    let capture = &CAPTURES[0];
    let (mut messages, _) = first_flight(capture);
    without_extension(&mut messages[0], 0xff01);
    let anchors = anchors();
    let mut buffers = Buffers::new();
    let mut c = client(&anchors, &mut buffers);
    drain(&mut c);
    // the transcript changes with the ServerHello, so the server's
    // Finished no longer matches; everything before it is taken
    feed(&mut c, &plain_record(22, &messages.concat())).unwrap();
    // the client's whole flight: ClientKeyExchange, ChangeCipherSpec and
    // its Finished, the last protected
    let flight = capture12::records(&drain(&mut c));
    let types: Vec<u8> = flight.iter().map(|r| r.0).collect();
    assert_eq!(types, [22, 20, 22]);
    assert_eq!(flight[0].1[0], 16);
    assert_eq!(flight[1].1, [1]);
    assert!(flight[2].1.len() > 16, "protected");
}

#[test]
fn the_downgrade_sentinels_are_refused_before_anything_else() {
    for tail in [*b"DOWNGRD\x01", *b"DOWNGRD\x00"] {
        let (error, sent) = refused(&CAPTURES[0], |m| {
            m[0][4 + 2 + 24..4 + 2 + 32].copy_from_slice(&tail)
        });
        assert_eq!(error, Error::Downgrade);
        assert_eq!(sent, alert(47));
        // with legacy_version 0x0302 too
        let (error, _) = refused(&CAPTURES[0], |m| {
            m[0][5] = 2;
            m[0][4 + 2 + 24..4 + 2 + 32].copy_from_slice(&tail);
        });
        assert_eq!(error, Error::Downgrade);
    }
}

#[test]
fn a_changed_server_key_exchange_fails_its_signature() {
    for capture in CAPTURES {
        let (error, sent) = refused(capture, |m| {
            let last = m[2].len() - 1;
            m[2][last] ^= 1;
        });
        assert_eq!(error, Error::BadSignature, "{}", capture.name);
        assert_eq!(sent, alert(51));
        // the server's public key, which the signature covers
        let (error, _) = refused(capture, |m| m[2][4 + 4 + 1] ^= 1);
        assert_eq!(error, Error::BadSignature, "{}", capture.name);
    }
}

#[test]
fn server_hello_done_must_end_its_record() {
    for capture in CAPTURES {
        let (error, sent) = refused(capture, |m| m.push(vec![0, 0, 0, 0]));
        assert_eq!(error, Error::UnexpectedMessage, "{}", capture.name);
        assert_eq!(sent, alert(10));
    }
}

#[test]
fn a_change_cipher_spec_before_the_keys_exist_is_refused() {
    for capture in CAPTURES {
        let (messages, _) = first_flight(capture);
        let anchors = anchors();
        let mut buffers = Buffers::new();
        let mut c = client(&anchors, &mut buffers);
        drain(&mut c);
        feed(&mut c, &plain_record(22, &messages[..2].concat())).unwrap();
        assert_eq!(
            feed(&mut c, &plain_record(20, &[1])),
            Err(Error::UnexpectedMessage)
        );
        assert_eq!(drain(&mut c), alert(10));
    }
}

#[test]
fn a_changed_server_finished_fails_its_record() {
    for capture in CAPTURES {
        let mut server = hex(capture.server_handshake);
        let last = server.len() - 1;
        server[last] ^= 1;
        let anchors = anchors();
        let mut buffers = Buffers::new();
        let mut c = client(&anchors, &mut buffers);
        drain(&mut c);
        assert_eq!(
            feed(&mut c, &server),
            Err(Error::BadRecordMac),
            "{}",
            capture.name
        );
        let sent = drain(&mut c);
        // the alert goes out under the client's new key, after its flight
        let records = capture12::records(&sent);
        assert_eq!(records.last().map(|r| r.0), Some(21));
        assert!(records.last().unwrap().1.len() > 2, "protected");
    }
}

#[test]
fn a_hello_request_during_the_handshake_is_ignored() {
    for capture in CAPTURES {
        let (mut messages, rest) = first_flight(capture);
        messages.insert(2, vec![0, 0, 0, 0]);
        messages.insert(1, vec![0, 0, 0, 0]);
        let mut server: Vec<u8> = messages.iter().flat_map(|m| plain_record(22, m)).collect();
        server.extend_from_slice(&rest);
        // not in the transcript: the Finished messages still match
        replay(capture, &server, usize::MAX);
    }
}

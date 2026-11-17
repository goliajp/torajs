//! The server `Connection` driven message by message: a client built from
//! this crate's `ClientHello` and `ServerFlight`, whose messages a test
//! can change before they go out. Every refusal of a `ClientHello`, of
//! a second `ClientHello` and of a client `Finished` ends in the alert
//! RFC 8446 names; a client's `record_size_limit` bounds every record the
//! server protects.

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use common::{Ext, join, split};
use conn::{open_all, plain_record, seal};
use server::{CPU, Kind, client_config, drain_server, feed_server, server_config};
use stepped::{HS, alert, hello, new_server, read_flight, split_flight};
use torajs_tls::client::ServerHelloMessage;
use torajs_tls::key_schedule::Suite;
use torajs_tls::record::ContentType;
use torajs_tls::server::RECOMMENDED_BUFFER_LEN;
use torajs_tls::{CipherSuite, Error, NamedGroup};

/// Feeds `records` to a fresh P-256 server and checks that it fails with
/// `error` and answers with the alert `code` in the clear.
fn refused(records: &[u8], error: Error, code: u8) {
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    assert_eq!(feed_server(&mut srv, records), Err(error));
    assert_eq!(drain_server(&mut srv), alert(code), "{error:?}");
    assert_eq!(srv.error(), Some(error));
}

/// A `ClientHello` record with its extensions changed by `change`.
fn changed(change: impl FnOnce(&mut Vec<u8>, &mut Vec<Ext>)) -> Vec<u8> {
    let (_, message) = hello(client_config());
    let (mut head, mut exts) = split(&message);
    change(&mut head, &mut exts);
    plain_record(HS, &join(&head, &exts))
}

fn set(exts: &mut [Ext], ty: u16, data: Vec<u8>) {
    exts.iter_mut().find(|(t, _)| *t == ty).unwrap().1 = data;
}

#[test]
fn client_hellos_the_server_refuses() {
    use Error::*;
    // TLS 1.2 only, or no supported_versions at all: protocol_version
    refused(
        &changed(|_, e| e.retain(|(t, _)| *t != 43)),
        ProtocolVersion,
        70,
    );
    refused(
        &changed(|_, e| set(e, 43, vec![2, 3, 3])),
        ProtocolVersion,
        70,
    );
    // legacy_version 0x0300 or older (§D.5); 0x0301 and later are left to
    // supported_versions
    for version in [[3, 0], [2, 0], [0, 0], [1, 3]] {
        refused(
            &changed(|h, _| h[..2].copy_from_slice(&version)),
            ProtocolVersion,
            70,
        );
    }
    // §9.2: no key_share, supported_groups or signature_algorithms
    for ty in [51, 10, 13] {
        refused(
            &changed(|_, e| e.retain(|(t, _)| *t != ty)),
            MissingExtension,
            109,
        );
    }
    // an extension listed twice (§4.2 names no alert; §6.2 decode_error),
    // anywhere in the block
    refused(&changed(|_, e| e.push(e[0].clone())), DecodeError, 50);
    refused(
        &changed(|_, e| {
            let last = e.last().unwrap().clone();
            e.insert(0, last);
        }),
        DecodeError,
        50,
    );
    // a key share for a group not in supported_groups (§4.2.8)
    refused(
        &changed(|_, e| set(e, 10, vec![0, 2, 0, 0x17])),
        IllegalParameter,
        47,
    );
    // two shares in one group
    refused(
        &changed(|_, e| {
            let share = e.iter().find(|(t, _)| *t == 51).unwrap().1[2..].to_vec();
            let mut list = share.clone();
            list.extend(&share);
            let mut data = (list.len() as u16).to_be_bytes().to_vec();
            data.extend(list);
            set(e, 51, data);
        }),
        IllegalParameter,
        47,
    );
    // record_size_limit below 64 (RFC 8449 §4)
    refused(
        &changed(|_, e| set(e, 28, vec![0, 63])),
        IllegalParameter,
        47,
    );
    // pre_shared_key not last (§4.2.11)
    refused(
        &changed(|_, e| e.insert(0, (41, vec![0, 0]))),
        IllegalParameter,
        47,
    );
    // pre_shared_key without psk_key_exchange_modes (§4.2.9)
    refused(
        &changed(|_, e| e.push((41, vec![0, 0]))),
        MissingExtension,
        109,
    );
    // a compression method besides null (§4.1.2)
    refused(
        &changed(|h, _| {
            let n = h.len();
            h.splice(n - 2.., [2, 1, 0]);
        }),
        IllegalParameter,
        47,
    );
    // malformed: an extension whose list runs past its end
    refused(
        &changed(|_, e| set(e, 13, vec![0, 3, 4, 3])),
        DecodeError,
        50,
    );
    // an empty key_exchange, out of the range <1..2^16-1> (§4.2.8): a
    // message that cannot be parsed is a decode_error (§6)
    refused(
        &changed(|_, e| set(e, 51, vec![0, 4, 0, 0x1d, 0, 0])),
        DecodeError,
        50,
    );
    // a suite list of an odd length
    refused(
        &changed(|h, _| {
            let at = 2 + 32 + 1 + usize::from(h[34]);
            h[at + 1] += 1;
            h.insert(at + 2, 0);
        }),
        DecodeError,
        50,
    );
}

#[test]
fn records_the_server_refuses_before_a_client_hello() {
    // change_cipher_spec before the first ClientHello (§5)
    refused(&[20, 3, 3, 0, 1, 1], Error::UnexpectedContentType, 10);
    // application data
    refused(&plain_record(23, b"x"), Error::UnexpectedMessage, 10);
    // a ClientHello that does not end its record (§5.1)
    let (_, message) = hello(client_config());
    let mut both = message.clone();
    both.extend([20, 0, 0, 0]);
    refused(&plain_record(HS, &both), Error::UnexpectedMessage, 10);
    // the peer's alert ends the connection, answered by no alert
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    let refusal = Err(Error::PeerAlert(torajs_tls::AlertDescription::DecodeError));
    assert_eq!(feed_server(&mut srv, &alert(50)), refusal);
    assert!(srv.send_buf().is_empty());
}

#[test]
fn a_wrong_client_finished_is_a_decrypt_error() {
    let config = client_config()
        .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
        .unwrap();
    let (hello, sent) = hello(config);
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
    let out = drain_server(&mut srv);
    let (mut flight, _) = read_flight(&hello, &sent, &out);
    let mut tx = flight.client_traffic_key().record_cipher(CPU);
    let done = flight.finish(&mut [0u8; 128]).unwrap();

    let mut wrong = vec![20, 0, 0, 32];
    wrong.extend([0u8; 32]);
    let record = seal(&mut tx, ContentType::Handshake, &wrong);
    let dummy_ccs = [20, 3, 3, 0, 1, 1];
    feed_server(&mut srv, &dummy_ccs).unwrap();
    assert_eq!(feed_server(&mut srv, &record), Err(Error::BadFinished));
    let suite = Suite::AES_128_GCM_SHA256;
    let mut rx = done
        .server_application_traffic_secret()
        .traffic_key(suite)
        .record_cipher(CPU);
    let answer = open_all(&mut rx, &drain_server(&mut srv));
    assert_eq!(answer, [(ContentType::Alert, vec![2, 51])]);
}

#[test]
fn at_most_32_dummy_change_cipher_specs_are_dropped() {
    let config = client_config()
        .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
        .unwrap();
    for count in [32, 33] {
        let (hello, sent) = hello(config);
        let (mut r, mut s) = (
            vec![0; RECOMMENDED_BUFFER_LEN],
            vec![0; RECOMMENDED_BUFFER_LEN],
        );
        let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
        let dummy_ccs = [20, 3, 3, 0, 1, 1];
        feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
        let out = drain_server(&mut srv);
        let (mut flight, _) = read_flight(&hello, &sent, &out);
        let mut tx = flight.client_traffic_key().record_cipher(CPU);
        let mut finished = vec![0u8; 128];
        let done = flight.finish(&mut finished).unwrap();
        for _ in 1..count {
            feed_server(&mut srv, &dummy_ccs).unwrap();
        }
        let last = feed_server(&mut srv, &dummy_ccs);
        if count == 32 {
            last.unwrap();
            let record = seal(
                &mut tx,
                ContentType::Handshake,
                &finished[..done.written_len()],
            );
            feed_server(&mut srv, &record).unwrap();
            assert!(!srv.is_handshaking());
            continue;
        }
        assert_eq!(last, Err(Error::UnexpectedMessage));
        let mut rx = done
            .server_application_traffic_secret()
            .traffic_key(Suite::AES_128_GCM_SHA256)
            .record_cipher(CPU);
        let answer = open_all(&mut rx, &drain_server(&mut srv));
        assert_eq!(answer, [(ContentType::Alert, vec![2, 10])]);
    }
}

#[test]
fn a_client_finished_of_the_wrong_length_is_a_decode_error() {
    let config = client_config()
        .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
        .unwrap();
    for len in [0usize, 31, 33, 48] {
        let (hello, sent) = hello(config);
        let (mut r, mut s) = (
            vec![0; RECOMMENDED_BUFFER_LEN],
            vec![0; RECOMMENDED_BUFFER_LEN],
        );
        let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
        feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
        let out = drain_server(&mut srv);
        let (mut flight, _) = read_flight(&hello, &sent, &out);
        let mut tx = flight.client_traffic_key().record_cipher(CPU);
        let done = flight.finish(&mut [0u8; 128]).unwrap();

        let mut wrong = vec![20, 0, 0, len as u8];
        wrong.resize(4 + len, 0);
        let record = seal(&mut tx, ContentType::Handshake, &wrong);
        assert_eq!(
            feed_server(&mut srv, &record),
            Err(Error::DecodeError),
            "{len}"
        );
        let mut rx = done
            .server_application_traffic_secret()
            .traffic_key(Suite::AES_128_GCM_SHA256)
            .record_cipher(CPU);
        let answer = open_all(&mut rx, &drain_server(&mut srv));
        assert_eq!(answer, [(ContentType::Alert, vec![2, 50])], "{len}");
    }
}

#[test]
fn records_stay_within_the_clients_record_size_limit() {
    let (hello, original) = hello(client_config());
    let (head, mut exts) = split(&original);
    set(&mut exts, 28, vec![0, 64]);
    let sent = join(&head, &exts);
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    // a chain of two certificates, so that the flight takes many records
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
    let out = drain_server(&mut srv);
    let (mut flight, records) = read_flight(&hello, &sent, &out);
    assert!(records.len() > 10);
    // 63 bytes of content, the type byte and the tag
    let (_, protected) = split_flight(&out);
    let mut rest = &protected[..];
    while !rest.is_empty() {
        let len = usize::from(u16::from_be_bytes([rest[3], rest[4]]));
        assert!(len <= 64 + 16, "{len}");
        rest = &rest[5 + len..];
    }

    let mut tx = flight.client_traffic_key().record_cipher(CPU);
    let mut finished = vec![0u8; 128];
    let done = flight.finish(&mut finished).unwrap();
    let record = seal(
        &mut tx,
        ContentType::Handshake,
        &finished[..done.written_len()],
    );
    feed_server(&mut srv, &[20, 3, 3, 0, 1, 1]).unwrap();
    feed_server(&mut srv, &record).unwrap();
    assert!(!srv.is_handshaking());
    assert_eq!(srv.peer_record_size_limit(), Some(64));
    let room = srv.write_plain().unwrap();
    assert_eq!(room.len(), 63);
}

#[test]
fn second_client_hellos_the_server_refuses() {
    let config = client_config()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::Secp256r1])
        .unwrap();
    type Change = fn(&mut Vec<u8>, &mut Vec<Ext>, &[Ext]);
    let changes: [(Change, Error); 5] = [
        // another legacy_session_id than the first ClientHello's (§4.1.2)
        (
            |h, _, _| {
                assert_eq!(h[34], 32);
                h[35] ^= 1;
            },
            Error::IllegalParameter,
        ),
        // the share of the first ClientHello again (§4.2.8)
        (
            |_, e, first| {
                set(
                    e,
                    51,
                    first.iter().find(|(t, _)| *t == 51).unwrap().1.clone(),
                )
            },
            Error::IllegalParameter,
        ),
        // early_data in the second ClientHello (§4.2.10)
        (|_, e, _| e.push((42, vec![])), Error::IllegalParameter),
        // two shares: the asked-for one and the first one
        (
            |_, e, first| {
                let old = &first.iter().find(|(t, _)| *t == 51).unwrap().1[2..];
                let new = e.iter().find(|(t, _)| *t == 51).unwrap().1[2..].to_vec();
                let mut list = new;
                list.extend(old);
                let mut data = (list.len() as u16).to_be_bytes().to_vec();
                data.extend(list);
                set(e, 51, data);
            },
            Error::IllegalParameter,
        ),
        // the suite of the HelloRetryRequest no longer offered
        (
            |h, _, _| {
                let at = 2 + 32 + 1 + usize::from(h[34]) + 2;
                h[at..at + 2].copy_from_slice(&[0x13, 0x07]);
            },
            Error::IllegalParameter,
        ),
    ];
    for (change, error) in changes {
        let (mut hello, first) = hello(config);
        let (mut r, mut s) = (
            vec![0; RECOMMENDED_BUFFER_LEN],
            vec![0; RECOMMENDED_BUFFER_LEN],
        );
        let mut srv = new_server(server, &mut r, &mut s);
        feed_server(&mut srv, &plain_record(HS, &first)).unwrap();
        let out = drain_server(&mut srv);
        let (retry, _) = split_flight(&out);
        let ServerHelloMessage::HelloRetryRequest(request) =
            ServerHelloMessage::parse(&retry).unwrap()
        else {
            panic!("not a HelloRetryRequest");
        };
        let mut second = vec![0; 2048];
        let len = hello.retry(&request, &mut second).unwrap();
        let (mut head, mut exts) = split(&second[..len]);
        let (_, first_exts) = split(&first);
        change(&mut head, &mut exts, &first_exts);
        let record = plain_record(HS, &join(&head, &exts));
        assert_eq!(feed_server(&mut srv, &record), Err(error));
        assert_eq!(drain_server(&mut srv), alert(47));
    }
}

#[test]
fn a_server_name_is_kept_without_its_trailing_dot() {
    let long = [
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61),
    ]
    .join(".");
    assert_eq!(long.len(), 253);
    let cases = [
        ("example.com.".to_owned(), Some("example.com")),
        (format!("{long}."), Some(long.as_str())),
        // not a DNS name: ignored
        ("127.0.0.1".to_owned(), None),
    ];
    for (sent, kept) in cases {
        let mut data = ((sent.len() + 3) as u16).to_be_bytes().to_vec();
        data.push(0);
        data.extend((sent.len() as u16).to_be_bytes());
        data.extend(sent.as_bytes());
        let record = changed(|_, e| set(e, 0, data));
        let (mut r, mut s) = (
            vec![0; RECOMMENDED_BUFFER_LEN],
            vec![0; RECOMMENDED_BUFFER_LEN],
        );
        let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
        feed_server(&mut srv, &record).unwrap();
        assert_eq!(srv.server_name(), kept, "{sent}");
    }
}

/// Feeds a `ClientHello` with `padding` bytes of padding, in records of
/// 2^14 bytes and each record as far as the receive buffer of `recv_len`
/// bytes takes it, and returns the result with what the server sent.
fn feed_long_hello(recv_len: usize, padding: usize) -> (Result<(), Error>, Vec<u8>) {
    let (_, message) = hello(client_config());
    let (head, mut exts) = split(&message);
    exts.insert(0, (21, vec![0; padding]));
    let message = join(&head, &exts);
    let mut bytes = Vec::new();
    for chunk in message.chunks(1 << 14) {
        bytes.extend(plain_record(HS, chunk));
    }
    let (mut r, mut s) = (vec![0; recv_len], vec![0; RECOMMENDED_BUFFER_LEN]);
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    let mut rest = &bytes[..];
    let mut result = Ok(());
    while !rest.is_empty() && result.is_ok() {
        let n = srv.recv_buf().len().min(rest.len());
        assert!(n > 0, "the server takes no more bytes");
        result = feed_server(&mut srv, &rest[..n]);
        rest = &rest[n..];
    }
    (result, drain_server(&mut srv))
}

#[test]
fn a_long_client_hello_needs_a_longer_receive_buffer() {
    // about 60 000 bytes, as large as the ClientHellos of test clients
    // with thousands of extensions or groups: past the recommended
    // receive buffer, within four times it
    let (result, out) = feed_long_hello(RECOMMENDED_BUFFER_LEN, 60_000);
    assert_eq!(result, Err(Error::BufferTooSmall));
    assert_eq!(out, alert(80));
    let (result, out) = feed_long_hello(4 * RECOMMENDED_BUFFER_LEN, 60_000);
    assert_eq!(result, Ok(()));
    assert_eq!(out[0], HS, "a ServerHello first");
}

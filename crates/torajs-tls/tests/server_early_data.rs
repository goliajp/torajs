//! A client that offers 0-RTT data the server does not accept: the
//! server skips the client's 0-RTT records, up to a bound, and goes on
//! with the handshake (RFC 8446 §4.2.10), after its full flight as after
//! a `HelloRetryRequest`.

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use common::{join, split};
use conn::{plain_record, seal};
use server::{
    CPU, Kind, Server, client_config, drain_server, feed_server, server_config, server_read,
};
use stepped::{CCS, HS, hello, new_server, read_flight, split_flight};
use torajs_tls::client::{ClientConfig, ClientHello, ServerHelloMessage};
use torajs_tls::key_schedule::Suite;
use torajs_tls::record::{ContentType, RecordCipher};
use torajs_tls::server::RECOMMENDED_BUFFER_LEN;
use torajs_tls::{CipherSuite, Error, NamedGroup};

/// How many bytes of 0-RTT records the server skips.
const SKIP_LIMIT: usize = 1 << 14;

/// A `ClientHello` of `config` that offers a pre-shared key and 0-RTT
/// data: `psk_key_exchange_modes`, `early_data`, then `pre_shared_key`.
fn early_hello(config: ClientConfig<'static>) -> (ClientHello<'static>, Vec<u8>) {
    let (hello, message) = hello(config);
    let (head, mut exts) = split(&message);
    exts.push((45, vec![1, 1]));
    exts.push((42, vec![]));
    // one identity of 4 bytes and its 32-byte binder
    let mut psk = vec![0, 10, 0, 4, 1, 2, 3, 4, 0, 0, 0, 0, 0, 33, 32];
    psk.extend([0x5a; 32]);
    exts.push((41, psk));
    (hello, join(&head, &exts))
}

/// A 0-RTT record of `len` bytes of content, under a key the server does
/// not have; its fragment is `len + 17` bytes.
fn zero_rtt(len: usize) -> Vec<u8> {
    let mut early = RecordCipher::aes_128_gcm(&[0x17; 16], &[0x29; 12], CPU);
    seal(&mut early, ContentType::ApplicationData, &vec![b'e'; len])
}

fn buffers() -> (Vec<u8>, Vec<u8>) {
    (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    )
}

/// A server that has answered `early_hello` with its full flight; the
/// client's `Finished` record, and its first application data record
/// carrying `ping`.
fn after_flight<'b>(r: &'b mut [u8], s: &'b mut [u8]) -> (Server<'b>, Vec<u8>, Vec<u8>) {
    let config = client_config()
        .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
        .unwrap();
    let (hello, sent) = early_hello(config);
    let mut srv = new_server(server_config(Kind::P256), r, s);
    feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
    let (mut flight, _) = read_flight(&hello, &sent, &drain_server(&mut srv));
    let mut tx = flight.client_traffic_key().record_cipher(CPU);
    let mut finished = vec![0u8; 128];
    let done = flight.finish(&mut finished).unwrap();
    let finished = seal(
        &mut tx,
        ContentType::Handshake,
        &finished[..done.written_len()],
    );
    let mut app = done
        .client_application_traffic_secret()
        .traffic_key(Suite::AES_128_GCM_SHA256)
        .record_cipher(CPU);
    let ping = seal(&mut app, ContentType::ApplicationData, b"ping");
    (srv, finished, ping)
}

#[test]
fn a_full_handshake_skips_the_records_it_cannot_read() {
    let (mut r, mut s) = buffers();
    let (mut srv, finished, ping) = after_flight(&mut r, &mut s);
    let mut early = CCS.to_vec();
    early.extend(zero_rtt(100));
    early.extend(zero_rtt(1000));
    feed_server(&mut srv, &early).unwrap();
    assert!(srv.is_handshaking());
    // one more, then the Finished and application data, in one go
    let mut rest = zero_rtt(0);
    rest.extend(&finished);
    rest.extend(&ping);
    feed_server(&mut srv, &rest).unwrap();
    assert!(!srv.is_handshaking());
    assert_eq!(server_read(&mut srv), b"ping");
    // the client's Finished ends the skipping
    assert_eq!(
        feed_server(&mut srv, &zero_rtt(10)),
        Err(Error::BadRecordMac)
    );
}

#[test]
fn the_skipped_bytes_are_bounded() {
    // two records whose fragments make up the bound exactly
    let first = 8000;
    let second = SKIP_LIMIT - (first + 17) - 17;
    for over in [false, true] {
        let (mut r, mut s) = buffers();
        let (mut srv, finished, ping) = after_flight(&mut r, &mut s);
        feed_server(&mut srv, &zero_rtt(first)).unwrap();
        feed_server(&mut srv, &zero_rtt(second)).unwrap();
        if over {
            // a record of no content is still 17 bytes over the bound
            assert_eq!(
                feed_server(&mut srv, &zero_rtt(0)),
                Err(Error::UnexpectedMessage)
            );
            assert_eq!(srv.error(), Some(Error::UnexpectedMessage));
        } else {
            feed_server(&mut srv, &finished).unwrap();
            feed_server(&mut srv, &ping).unwrap();
            assert_eq!(server_read(&mut srv), b"ping");
        }
    }
}

/// A server that has answered `early_hello` with a `HelloRetryRequest`,
/// and the second `ClientHello` record.
fn after_retry<'b>(r: &'b mut [u8], s: &'b mut [u8], early: bool) -> (Server<'b>, Vec<u8>) {
    let config = client_config()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::Secp256r1])
        .unwrap();
    let (mut hello, first) = if early {
        early_hello(config)
    } else {
        hello(config)
    };
    let mut srv = new_server(server, r, s);
    feed_server(&mut srv, &plain_record(HS, &first)).unwrap();
    let (retry, _) = split_flight(&drain_server(&mut srv));
    let ServerHelloMessage::HelloRetryRequest(request) = ServerHelloMessage::parse(&retry).unwrap()
    else {
        panic!("not a HelloRetryRequest");
    };
    let mut second = vec![0; 2048];
    let len = hello.retry(&request, &mut second).unwrap();
    (srv, plain_record(HS, &second[..len]))
}

#[test]
fn after_a_hello_retry_request_unprotected_records_are_skipped() {
    let (mut r, mut s) = buffers();
    let (mut srv, second) = after_retry(&mut r, &mut s, true);
    let mut early = CCS.to_vec();
    early.extend(zero_rtt(300));
    early.extend(zero_rtt(5000));
    feed_server(&mut srv, &early).unwrap();
    feed_server(&mut srv, &second).unwrap();
    assert!(srv.hello_retried());
    let out = drain_server(&mut srv);
    // a ServerHello
    assert_eq!((out[0], out[5]), (22, 2));
    // the second ClientHello ends the skipping
    assert_eq!(
        feed_server(&mut srv, &zero_rtt(10)),
        Err(Error::BadRecordMac)
    );

    let (mut r, mut s) = buffers();
    let (mut srv, _) = after_retry(&mut r, &mut s, true);
    feed_server(&mut srv, &zero_rtt(SKIP_LIMIT - 17)).unwrap();
    assert_eq!(
        feed_server(&mut srv, &zero_rtt(0)),
        Err(Error::UnexpectedMessage)
    );
}

#[test]
fn without_early_data_nothing_is_skipped() {
    let (mut r, mut s) = buffers();
    let (mut srv, _) = after_retry(&mut r, &mut s, false);
    assert_eq!(
        feed_server(&mut srv, &zero_rtt(10)),
        Err(Error::UnexpectedMessage)
    );

    let (mut r, mut s) = buffers();
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    let (_, sent) = hello(client_config());
    feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
    assert_eq!(
        feed_server(&mut srv, &zero_rtt(10)),
        Err(Error::BadRecordMac)
    );
}

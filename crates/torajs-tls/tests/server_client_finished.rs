//! The server `Connection` driven message by message up to the client's
//! `Finished`: a wrong or wrongly sized `Finished` ends in the alert RFC
//! 8446 names, and dummy `change_cipher_spec` records are dropped up to a
//! bound.

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use conn::{open_all, plain_record, seal};
use server::{CPU, Kind, client_config, drain_server, feed_server, server_config};
use stepped::{HS, hello, new_server, read_flight};
use torajs_tls::key_schedule::Suite;
use torajs_tls::record::ContentType;
use torajs_tls::server::RECOMMENDED_BUFFER_LEN;
use torajs_tls::{CipherSuite, Error};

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
fn a_client_finished_longer_than_any_hash_is_refused_at_its_first_record() {
    let config = client_config()
        .with_cipher_suites(&[CipherSuite::Aes128GcmSha256])
        .unwrap();
    // 48 is the SHA-384 length, the most a Finished may hold; 2^24 - 1 is
    // the most its length field says, far past the receive buffer
    for len in [48usize, 49, 0x30000, (1 << 24) - 1] {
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

        // the header and the first part of the body, the rest not sent
        let mut first = vec![20, (len >> 16) as u8, (len >> 8) as u8, len as u8];
        first.resize(4 + len.min(16), 0);
        let record = seal(&mut tx, ContentType::Handshake, &first);
        let fed = feed_server(&mut srv, &record);
        if len == 48 {
            fed.unwrap();
            assert!(drain_server(&mut srv).is_empty());
            assert!(srv.is_handshaking());
            continue;
        }
        assert_eq!(fed, Err(Error::DecodeError), "{len}");
        let mut rx = done
            .server_application_traffic_secret()
            .traffic_key(Suite::AES_128_GCM_SHA256)
            .record_cipher(CPU);
        let answer = open_all(&mut rx, &drain_server(&mut srv));
        assert_eq!(answer, [(ContentType::Alert, vec![2, 50])], "{len}");
    }
}

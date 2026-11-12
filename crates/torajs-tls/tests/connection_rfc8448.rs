//! A whole connection of RFC 8448 §3 through `Connection`: the server's
//! records go in as the trace has them, and every record the client
//! sends after its `ClientHello` comes out byte for byte as in the trace.
//!
//! The trace's `ClientHello` carries offers this crate does not make, so
//! its transcript cannot come from `Connection::new`; the connection takes
//! over from a `ServerFlight` made over the trace's own hello messages.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/flight.rs"]
mod flight;

use common::hex;
use conn::{CPU, drain, feed, feed_in, read_all, write};
use flight::{AcceptAll, NOW, server_messages, trace_config, trace_flight, trace_hello};
use torajs_crypto::sha2::Sha384;
use torajs_tls::client::{ClientConfig, Connection, ServerCheck, ServerFlight, ServerHelloMessage};
use torajs_tls::key_schedule::Transcript;
use torajs_tls::record::HEADER_LEN;
use torajs_tls::{CipherSuite, Error, MIN_BUFFER_LEN, NamedGroup, SignatureScheme};
use torajs_x509::ServerName;

include!("data/rfc8448_s3.rs");

/// The trace from the server's handshake record to both `close_notify`s,
/// with the server's records handed over `chunk` bytes at a time.
fn whole_trace(chunk: usize) {
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let flight = trace_flight(trace_config(), AcceptAll, NOW);
    let mut c = Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap();
    assert!(c.is_handshaking());
    assert_eq!(c.cipher_suite(), Some(CipherSuite::Aes128GcmSha256));
    assert_eq!(c.key_exchange_group(), Some(NamedGroup::X25519));
    assert!(!c.hello_retried());
    assert_eq!(c.peer_record_size_limit(), None);
    assert_eq!(
        c.export_keying_material(b"label", b"", &mut [0; 32]),
        Err(Error::InvalidCall)
    );

    // the server's flight; the client answers with its Finished alone,
    // the trace's client being out of the compatibility mode
    feed_in(&mut c, &hex(SERVER_HS_RECORD), chunk).unwrap();
    assert!(!c.is_handshaking());
    assert_eq!(drain(&mut c), hex(CLIENT_FINISHED_RECORD));
    assert_eq!(c.alpn(), None);
    // the trace's CertificateVerify is signed with rsa_pss_rsae_sha256
    assert_eq!(
        c.peer_signature_scheme(),
        Some(SignatureScheme::RsaPssRsaeSha256)
    );
    // the trace's EncryptedExtensions holds record_size_limit 2^14 + 1
    assert_eq!(c.peer_record_size_limit(), Some(0x4001));
    check_exporter(&c);

    // the NewSessionTicket is checked and dropped
    feed_in(&mut c, &hex(SERVER_NST_RECORD), chunk).unwrap();
    assert!(c.read_plain().is_empty() && c.send_buf().is_empty());

    // application data both ways
    write(&mut c, &hex(CLIENT_APPDATA_PAYLOAD));
    assert_eq!(drain(&mut c), hex(CLIENT_APPDATA_RECORD));
    feed_in(&mut c, &hex(SERVER_APPDATA_RECORD), chunk).unwrap();
    assert_eq!(read_all(&mut c), hex(SERVER_APPDATA_PAYLOAD));

    // close_notify both ways
    c.close().unwrap();
    assert_eq!(drain(&mut c), hex(CLIENT_ALERT_RECORD));
    assert!(!c.peer_closed());
    feed_in(&mut c, &hex(SERVER_ALERT_RECORD), chunk).unwrap();
    assert!(c.peer_closed());
    assert_eq!(c.error(), None);
    assert!(c.recv_buf().is_empty());
    check_exporter(&c);
}

/// The expected values were computed outside this crate with Python's
/// `hashlib` and `hmac`, from the trace's exporter_master_secret
/// (fe22f881...d3cf50) by RFC 8446 §7.5 and RFC 5869.
fn check_exporter<V: torajs_tls::client::ServerCertVerifier>(c: &Connection<'_, '_, V>) {
    let label = b"EXPERIMENTAL torajs";
    // two HKDF-Expand blocks
    let mut out = [0; 42];
    c.export_keying_material(label, b"context", &mut out)
        .unwrap();
    assert_eq!(
        out[..],
        hex("8c21a1f99aa6963361001a0c6749861f5192553f625a25fa9c95aafa9cdbdbf56cc18958fc00185f6bc7")
    );
    let mut out = [0; 32];
    c.export_keying_material(label, b"", &mut out).unwrap();
    assert_eq!(
        out[..],
        hex("b76197889058de2197ace9d10206c22c82118ccecbf443f19452303f0fa922f3")
    );
    // the limits of HkdfLabel and HKDF-Expand
    assert_eq!(
        c.export_keying_material(b"", b"", &mut out),
        Err(Error::InvalidCall)
    );
    let mut long = [0; 255 * 32 + 1];
    assert_eq!(
        c.export_keying_material(label, b"", &mut long),
        Err(Error::MessageTooLong)
    );
    assert_eq!(
        c.export_keying_material(label, b"", &mut long[..255 * 32]),
        Ok(())
    );
    assert_eq!(
        c.export_keying_material(&[b'a'; 250], b"", &mut out),
        Err(Error::MessageTooLong)
    );
    assert_eq!(
        c.export_keying_material(&[b'a'; 249], b"", &mut out),
        Ok(())
    );
}

#[test]
fn rfc8448_whole_connection() {
    whole_trace(usize::MAX);
}

#[test]
fn rfc8448_whole_connection_a_byte_at_a_time() {
    whole_trace(1);
}

#[test]
fn rfc8448_server_records_in_one_read() {
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let flight = trace_flight(trace_config(), AcceptAll, NOW);
    let mut c = Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap();
    let mut bytes = hex(SERVER_HS_RECORD);
    bytes.extend(hex(SERVER_NST_RECORD));
    bytes.extend(hex(SERVER_APPDATA_RECORD));
    bytes.extend(hex(SERVER_ALERT_RECORD));
    feed(&mut c, &bytes).unwrap();
    assert_eq!(drain(&mut c), hex(CLIENT_FINISHED_RECORD));
    // the alert waits behind the data
    assert!(!c.peer_closed());
    assert_eq!(read_all(&mut c), hex(SERVER_APPDATA_PAYLOAD));
    assert!(c.peer_closed());
    // the client still writes after the server's close_notify
    write(&mut c, &hex(CLIENT_APPDATA_PAYLOAD));
    c.close().unwrap();
    let mut expected = hex(CLIENT_APPDATA_RECORD);
    expected.extend(hex(CLIENT_ALERT_RECORD));
    assert_eq!(drain(&mut c), expected);
}

/// `Connection::new` writes the `ClientHello` record and takes the
/// trace's `ServerHello`; the keys differ from the trace's from there,
/// since the two `ClientHello`s differ.
#[test]
fn rfc8448_client_hello_and_server_hello() {
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let mut expected = [0u8; 512];
    let len = trace_hello(trace_config())
        .encode_record(&mut expected)
        .unwrap();
    let hello = trace_hello(trace_config());
    let name = ServerName::try_from("server").unwrap();
    let check = ServerCheck::new(AcceptAll, NOW).with_server_name(name);
    let mut c = Connection::new(hello, check, CPU, &mut r, &mut s).unwrap();
    assert_eq!(drain(&mut c), expected[..len]);
    assert_eq!(expected[..3], [0x16, 0x03, 0x01]);
    assert_eq!(c.cipher_suite(), None);
    feed(&mut c, &hex(SERVER_HELLO_RECORD)).unwrap();
    assert_eq!(c.cipher_suite(), Some(CipherSuite::Aes128GcmSha256));
    assert!(c.is_handshaking());
    assert!(c.send_buf().is_empty());
    // the trace's handshake record does not open under this transcript
    assert_eq!(
        feed(&mut c, &hex(SERVER_HS_RECORD)),
        Err(Error::BadRecordMac)
    );
    // the alert goes out under the client's handshake key
    let alert = drain(&mut c);
    assert_eq!(alert[..HEADER_LEN], [0x17, 0x03, 0x03, 0x00, 0x13]);
}

#[test]
fn buffers_must_hold_a_record() {
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN - 1], vec![0; MIN_BUFFER_LEN]);
    let flight = trace_flight(trace_config(), AcceptAll, NOW);
    let result = Connection::from_flight(flight, CPU, &mut r, &mut s);
    assert_eq!(result.err(), Some(Error::BufferTooSmall));
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN - 1]);
    let hello = trace_hello(trace_config());
    let result = Connection::new(hello, ServerCheck::new(AcceptAll, NOW), CPU, &mut r, &mut s);
    assert_eq!(result.err(), Some(Error::BufferTooSmall));
    // without a name to check the certificate for
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let unnamed = ClientConfig::new().with_middlebox_compatibility(false);
    let unnamed = trace_hello(unnamed);
    let result = Connection::new(
        unnamed,
        ServerCheck::new(AcceptAll, NOW),
        CPU,
        &mut r,
        &mut s,
    );
    assert_eq!(result.err(), Some(Error::InvalidServerName));
}

#[test]
fn a_flight_that_has_read_a_message_is_refused() {
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let mut flight = trace_flight(trace_config(), AcceptAll, NOW);
    let [encrypted_extensions, ..] = server_messages();
    let _ = flight.read(&encrypted_extensions).unwrap();
    let result = Connection::from_flight(flight, CPU, &mut r, &mut s);
    assert_eq!(result.err(), Some(Error::InvalidCall));
}

/// `from_flight` takes a flight under either hash; this one is the
/// trace's with `TLS_AES_256_GCM_SHA384` chosen instead.
#[test]
fn a_sha384_flight_is_taken_over() {
    let mut payload = hex(SERVER_HELLO_PAYLOAD);
    // type, length, version, random, empty session id, then the suite
    assert_eq!(payload[38..41], [0, 0x13, 0x01]);
    payload[40] = 0x02;
    let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&payload).unwrap() else {
        panic!("not a ServerHello");
    };
    let hello = trace_hello(trace_config());
    let name = ServerName::try_from("server").unwrap();
    let check = ServerCheck::new(AcceptAll, NOW).with_server_name(name);
    let flight = ServerFlight::<Sha384, _>::new(&hello, &sh, Transcript::new(), check).unwrap();
    let (mut r, mut s) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let c = Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap();
    assert!(c.is_handshaking());
    assert_eq!(c.cipher_suite(), Some(CipherSuite::Aes256GcmSha384));
}

#[test]
fn connections_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Connection<'static, 'static, AcceptAll>>();
}

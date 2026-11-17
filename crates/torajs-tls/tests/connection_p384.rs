//! A whole connection from `Connection::new` against a server whose every
//! message, secret and key comes from an independent implementation
//! (`data/handshake_p384.rs`): a `HelloRetryRequest` to P-256 with a
//! cookie, `TLS_AES_256_GCM_SHA384`, the middlebox compatibility mode, a
//! `CertificateRequest` answered with an empty `Certificate`, ALPN, a
//! `record_size_limit` of 64, then application data, a `KeyUpdate` and
//! `close_notify`. The refusals before the handshake completes follow.

mod common;
#[path = "common/conn.rs"]
mod conn;

use common::{Script, hex, hex_array};
use conn::{AcceptAll, CPU, drain, feed, feed_in, open_all, plain_record, read_all, seal, write};
use torajs_tls::client::{
    ClientConfig, ClientHello, Connection, DnsName, KeyUpdateRequest, ServerCheck,
};
use torajs_tls::record::{ContentType, RecordCipher};
use torajs_tls::{AlertDescription, CipherSuite, Error, MIN_BUFFER_LEN, NamedGroup};
use torajs_x509::UnixTime;

include!("data/handshake_p384.rs");

const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];
const NOW: UnixTime = UnixTime::from_secs(1_800_000_000);
const CCS: [u8; 6] = [20, 3, 3, 0, 1, 1];
const HS: ContentType = ContentType::Handshake;
const APP: ContentType = ContentType::ApplicationData;

type Conn<'b> = Connection<'static, 'b, AcceptAll>;

fn cipher(key: &str, iv: &str) -> RecordCipher {
    RecordCipher::aes_256_gcm(&hex_array(key), &hex_array(iv), CPU)
}

/// A connection whose `ClientHello` has been sent.
fn start<'b>(r: &'b mut [u8], s: &'b mut [u8]) -> Conn<'b> {
    // the independent server's trace offers X25519 and P-256 only
    let config = ClientConfig::new()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap()
        .with_server_name(DnsName::new("example.com").unwrap())
        .with_alpn(ALPN)
        .unwrap();
    let mut entropy = Script::new(&[
        &hex(CLIENT_RANDOM),
        &hex(SESSION_ID),
        &hex(X25519_PRIVATE),
        &hex(P256_SEED),
    ]);
    let hello = ClientHello::new(config, &mut entropy).unwrap();
    let check = ServerCheck::new(AcceptAll, NOW);
    let mut c = Connection::new(hello, check, CPU, r, s).unwrap();
    let mut first = vec![0x16, 3, 1, 0, 0];
    first[3..5].copy_from_slice(&(hex(CLIENT_HELLO_1).len() as u16).to_be_bytes());
    first.extend(hex(CLIENT_HELLO_1));
    assert_eq!(drain(&mut c), first);
    c
}

/// The server's `HelloRetryRequest` and dummy `change_cipher_spec`, then
/// its `ServerHello`.
fn hello_records() -> (Vec<u8>, Vec<u8>) {
    let mut retry = plain_record(22, &hex(HELLO_RETRY_REQUEST));
    retry.extend(CCS);
    (retry, plain_record(22, &hex(SERVER_HELLO)))
}

/// The server's encrypted flight, as two records split inside the
/// `Certificate`.
fn flight_records(server_hs: &mut RecordCipher) -> Vec<u8> {
    let mut flight = hex(ENCRYPTED_EXTENSIONS);
    flight.extend(hex(CERTIFICATE_REQUEST));
    let split = flight.len() + 100;
    flight.extend(hex(CERTIFICATE));
    flight.extend(hex(CERTIFICATE_VERIFY));
    flight.extend(hex(SERVER_FINISHED));
    let mut records = seal(server_hs, HS, &flight[..split]);
    records.extend(seal(server_hs, HS, &flight[split..]));
    records
}

/// A connection whose handshake is complete, with the server's
/// application traffic ciphers.
fn established<'b>(r: &'b mut [u8], s: &'b mut [u8]) -> (Conn<'b>, RecordCipher, RecordCipher) {
    let mut c = start(r, s);
    let (retry, server_hello) = hello_records();
    feed(&mut c, &retry).unwrap();
    let _ = drain(&mut c);
    feed(&mut c, &server_hello).unwrap();
    feed(
        &mut c,
        &flight_records(&mut cipher(SERVER_HS_KEY, SERVER_HS_IV)),
    )
    .unwrap();
    let _ = drain(&mut c);
    let tx = cipher(SERVER_AP_KEY, SERVER_AP_IV);
    let rx = cipher(CLIENT_AP_KEY, CLIENT_AP_IV);
    (c, tx, rx)
}

fn buffers() -> (Vec<u8>, Vec<u8>) {
    (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN])
}

#[test]
fn a_whole_connection_against_an_independent_server() {
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    let (retry, server_hello) = hello_records();

    // the retry: the dummy change_cipher_spec, then the second hello
    assert!(!c.hello_retried());
    feed(&mut c, &retry).unwrap();
    assert!(c.hello_retried());
    assert_eq!(c.key_exchange_group(), None);
    let mut second = CCS.to_vec();
    second.extend(plain_record(22, &hex(CLIENT_HELLO_2)));
    assert_eq!(drain(&mut c), second);
    feed(&mut c, &server_hello).unwrap();
    assert_eq!(c.cipher_suite(), Some(CipherSuite::Aes256GcmSha384));
    assert_eq!(c.key_exchange_group(), Some(NamedGroup::Secp256r1));
    assert!(c.send_buf().is_empty());

    // the encrypted flight, a few bytes at a time; the answer is one
    // record, with no second change_cipher_spec
    let flight = flight_records(&mut cipher(SERVER_HS_KEY, SERVER_HS_IV));
    feed_in(&mut c, &flight, 7).unwrap();
    assert!(!c.is_handshaking());
    let mut answer = hex(CLIENT_CERTIFICATE);
    answer.extend(hex(CLIENT_FINISHED));
    let sent = drain(&mut c);
    assert_eq!(
        open_all(&mut cipher(CLIENT_HS_KEY, CLIENT_HS_IV), &sent),
        [(HS, answer)]
    );
    assert_eq!(c.alpn(), Some(&b"h2"[..]));
    assert_eq!(c.peer_record_size_limit(), Some(64));

    // record_size_limit 64: at most 63 bytes of content per record
    let mut server_tx = cipher(SERVER_AP_KEY, SERVER_AP_IV);
    let mut server_rx = cipher(CLIENT_AP_KEY, CLIENT_AP_IV);
    assert_eq!(c.write_plain().unwrap().len(), 63);
    let data: Vec<u8> = (0..100).collect();
    write(&mut c, &data);
    let records = open_all(&mut server_rx, &drain(&mut c));
    assert_eq!(
        records,
        [(APP, data[..63].to_vec()), (APP, data[63..].to_vec())]
    );
    feed(&mut c, &seal(&mut server_tx, APP, b"hello")).unwrap();
    assert_eq!(read_all(&mut c), b"hello");

    // the server updates its key and asks for the client's, which goes
    // out before the client's next application data (§4.6.3)
    feed(&mut c, &seal(&mut server_tx, HS, &[24, 0, 0, 1, 1])).unwrap();
    assert!(c.send_buf().is_empty());
    let mut server_tx = cipher(SERVER_AP_1_KEY, SERVER_AP_1_IV);
    feed(&mut c, &seal(&mut server_tx, APP, b"again")).unwrap();
    assert_eq!(read_all(&mut c), b"again");
    write(&mut c, b"bye");
    c.close().unwrap();
    let out = drain(&mut c);
    // a KeyUpdate record: header, message, content type, tag
    let (update, rest) = out.split_at(5 + 5 + 1 + 16);
    assert_eq!(
        open_all(&mut server_rx, update),
        [(HS, vec![24, 0, 0, 1, 0])]
    );
    let mut server_rx = cipher(CLIENT_AP_1_KEY, CLIENT_AP_1_IV);
    let alert = (ContentType::Alert, vec![1, 0]);
    let last = open_all(&mut server_rx, rest);
    assert_eq!(last, [(APP, b"bye".to_vec()), alert.clone()]);
    feed(&mut c, &seal(&mut server_tx, ContentType::Alert, &alert.1)).unwrap();
    assert!(c.peer_closed());
}

/// Feeds `bytes` and checks that the connection fails with `error`,
/// sending `alert` (already protected or not) or nothing.
#[track_caller]
fn fails(c: &mut Conn<'_>, bytes: &[u8], error: Error) -> Vec<u8> {
    assert_eq!(feed(c, bytes), Err(error));
    assert_eq!(c.error(), Some(error));
    assert_eq!(c.recv_ack(0), Err(error));
    drain(c)
}

#[test]
fn at_most_32_dummy_change_cipher_specs_are_dropped() {
    // 31 before the retry and its own: the handshake completes
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    for _ in 0..31 {
        feed(&mut c, &CCS).unwrap();
    }
    let (retry, server_hello) = hello_records();
    feed(&mut c, &retry).unwrap();
    let _ = drain(&mut c);
    feed(&mut c, &server_hello).unwrap();
    feed(
        &mut c,
        &flight_records(&mut cipher(SERVER_HS_KEY, SERVER_HS_IV)),
    )
    .unwrap();
    assert!(!c.is_handshaking());
    // the 33rd is refused
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    for _ in 0..32 {
        feed(&mut c, &CCS).unwrap();
    }
    let sent = fails(&mut c, &CCS, Error::UnexpectedMessage);
    assert_eq!(sent, plain_record(21, &[2, 10]));
}

#[test]
fn before_the_server_hello() {
    let unexpected = |error: Error| plain_record(21, &[2, u8::from(error.alert().unwrap())]);
    let retry = hex(HELLO_RETRY_REQUEST);
    let cases: [(Vec<u8>, Error); 7] = [
        // application data before any key
        (plain_record(23, b"x"), Error::UnexpectedMessage),
        // a change_cipher_spec other than the byte 1
        (plain_record(20, &[2]), Error::BadChangeCipherSpec),
        (plain_record(20, &[1, 1]), Error::BadChangeCipherSpec),
        // a message other than a hello
        (
            plain_record(22, &[8, 0, 0, 2, 0, 0]),
            Error::UnexpectedMessage,
        ),
        // a HelloRetryRequest must end its record
        (
            plain_record(22, &[retry.clone(), vec![2, 0]].concat()),
            Error::UnexpectedMessage,
        ),
        // a change_cipher_spec between the parts of a message (§5.1)
        (
            [plain_record(22, &retry[..10]), CCS.to_vec()].concat(),
            Error::UnexpectedMessage,
        ),
        (plain_record(21, &[2, 1, 0]), Error::DecodeError),
    ];
    for (bytes, error) in cases {
        let (mut r, mut s) = buffers();
        let mut c = start(&mut r, &mut s);
        // nothing answers a message refused for what follows it
        let sent = fails(&mut c, &bytes, error);
        assert_eq!(sent, unexpected(error), "{error:?}");
    }
    // an alert from the server is answered by none (§6.2), close_notify
    // included while the handshake goes on
    for (alert, description) in [
        ([2, 40], AlertDescription::HandshakeFailure),
        ([1, 0], AlertDescription::CloseNotify),
    ] {
        let (mut r, mut s) = buffers();
        let mut c = start(&mut r, &mut s);
        let sent = fails(
            &mut c,
            &plain_record(21, &alert),
            Error::PeerAlert(description),
        );
        assert!(sent.is_empty());
    }
    // nothing to write or close yet
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    assert_eq!(c.write_plain().err(), Some(Error::InvalidCall));
    assert_eq!(c.close(), Err(Error::InvalidCall));
    assert_eq!(
        c.key_update(KeyUpdateRequest::Requested),
        Err(Error::InvalidCall)
    );
    assert_eq!(c.encrypt_in_place(0), Err(Error::InvalidCall));
    assert_eq!(c.send_ack(1), Err(Error::InvalidCall));
    assert_eq!(c.recv_ack(MIN_BUFFER_LEN + 1), Err(Error::InvalidCall));
    assert_eq!(c.error(), None);
}

#[test]
fn a_second_retry_is_refused() {
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    let (retry, _) = hello_records();
    feed(&mut c, &retry).unwrap();
    let _ = drain(&mut c);
    let again = plain_record(22, &hex(HELLO_RETRY_REQUEST));
    assert_eq!(
        fails(&mut c, &again, Error::UnexpectedMessage),
        plain_record(21, &[2, 10])
    );
}

#[test]
fn a_server_hello_after_a_retry_keeps_tls13() {
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    let (retry, _) = hello_records();
    feed(&mut c, &retry).unwrap();
    let _ = drain(&mut c);
    // no supported_versions: the version the request selected changed
    let mut tls12 = hex("020000280303");
    tls12.extend_from_slice(&[0x11; 32]);
    tls12.extend_from_slice(&hex("00 1302 00 0000"));
    assert_eq!(
        fails(&mut c, &plain_record(22, &tls12), Error::IllegalParameter),
        plain_record(21, &[2, 47])
    );
}

/// Feeds the hellos and the first `n` messages of the server's flight in
/// one record with `extra` after them (or, without `extra`, an
/// application data record after it), and returns the connection's error
/// and what it sent.
fn flight_with(n: usize, extra: &[u8]) -> (Result<(), Error>, Vec<u8>) {
    let (mut r, mut s) = buffers();
    let mut c = start(&mut r, &mut s);
    let (retry, server_hello) = hello_records();
    feed(&mut c, &retry).unwrap();
    let _ = drain(&mut c);
    feed(&mut c, &server_hello).unwrap();
    let messages = [
        ENCRYPTED_EXTENSIONS,
        CERTIFICATE_REQUEST,
        CERTIFICATE,
        CERTIFICATE_VERIFY,
        SERVER_FINISHED,
    ];
    let mut content: Vec<u8> = messages[..n].iter().flat_map(|m| hex(m)).collect();
    content.extend_from_slice(extra);
    let mut server_hs = cipher(SERVER_HS_KEY, SERVER_HS_IV);
    let mut bytes = seal(&mut server_hs, HS, &content);
    if extra.is_empty() {
        bytes.extend(seal(&mut server_hs, APP, b"early"));
    }
    let result = feed(&mut c, &bytes);
    (result, drain(&mut c))
}

#[test]
fn during_the_servers_flight() {
    let alert = vec![(ContentType::Alert, vec![2, 10])];
    let client_hs = || cipher(CLIENT_HS_KEY, CLIENT_HS_IV);
    // application data under the handshake key, before the server's
    // Finished; the alert goes out under the client's handshake key
    let (result, sent) = flight_with(2, b"");
    assert_eq!(result, Err(Error::UnexpectedMessage));
    assert_eq!(open_all(&mut client_hs(), &sent), alert);
    // a ServerHello again, a message out of order
    let (result, sent) = flight_with(1, &hex(SERVER_HELLO));
    assert_eq!(result, Err(Error::UnexpectedMessage));
    assert_eq!(open_all(&mut client_hs(), &sent), alert);
    // the Finished must end its record, which is checked before the
    // client answers it: the alert alone goes out, under the handshake key
    let (result, sent) = flight_with(5, &[24, 0, 0, 1, 0]);
    assert_eq!(result, Err(Error::UnexpectedMessage));
    assert_eq!(open_all(&mut client_hs(), &sent), alert);
}

#[test]
fn after_the_servers_finished() {
    // a change_cipher_spec is no longer dropped (§5)
    let (mut r, mut s) = buffers();
    let (mut c, _, mut server_rx) = established(&mut r, &mut s);
    let sent = fails(&mut c, &CCS, Error::UnexpectedContentType);
    assert_eq!(
        open_all(&mut server_rx, &sent),
        [(ContentType::Alert, vec![2, 10])]
    );
    // nor is an unprotected record taken
    let (mut r, mut s) = buffers();
    let (mut c, _, mut server_rx) = established(&mut r, &mut s);
    let sent = fails(
        &mut c,
        &plain_record(21, &[1, 0]),
        Error::UnexpectedContentType,
    );
    assert_eq!(
        open_all(&mut server_rx, &sent),
        [(ContentType::Alert, vec![2, 10])]
    );
    // a CertificateRequest after the handshake: no post_handshake_auth
    let (mut r, mut s) = buffers();
    let (mut c, mut server_tx, mut server_rx) = established(&mut r, &mut s);
    let request = seal(&mut server_tx, HS, &hex(CERTIFICATE_REQUEST));
    let sent = fails(&mut c, &request, Error::UnexpectedMessage);
    assert_eq!(
        open_all(&mut server_rx, &sent),
        [(ContentType::Alert, vec![2, 10])]
    );
}

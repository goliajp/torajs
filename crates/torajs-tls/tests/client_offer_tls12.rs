//! A client that offers TLS 1.2: its `ClientHello`, its configuration, and
//! where a connection forks to TLS 1.2 or refuses to.
#![cfg(feature = "tls12")]

mod common;
#[path = "common/conn.rs"]
mod conn;

use common::{Script, join_typed, split};
use conn::{AcceptAll, CPU, feed, plain_record};
use torajs_tls::client::{ClientConfig, ClientHello, Connection, DnsName, ServerCheck};
use torajs_tls::record::HEADER_LEN;
use torajs_tls::torajs_x509::UnixTime;
use torajs_tls::{CipherSuite, Error, MIN_BUFFER_LEN, ProtocolVersion};

const ALPN: &[&[u8]] = &[b"h2"];
const CERT: &[u8] = include_bytes!("data/server/p256.crt.der");

fn entropy() -> Script {
    Script::new(&[&[0x11; 32], &[0x22; 32], &[0x33; 32], &[0x44; 32]])
}

fn config() -> ClientConfig<'static> {
    ClientConfig::new()
        .with_server_name(DnsName::new("example.com").unwrap())
        .with_alpn(ALPN)
        .unwrap()
}

fn hello_bytes(config: ClientConfig<'static>) -> Vec<u8> {
    let hello = ClientHello::new(config, &mut entropy()).unwrap();
    let mut out = [0u8; 1024];
    let len = hello.encode(&mut out).unwrap();
    out[..len].to_vec()
}

#[test]
fn the_default_configuration_leaves_the_client_hello_as_it_was() {
    let tls13 = config().with_min_version(ProtocolVersion::Tls13);
    assert_eq!(tls13, config());
    assert_eq!(hello_bytes(tls13), hello_bytes(config()));
    assert_eq!(config().min_version(), ProtocolVersion::Tls13);
}

#[test]
fn offering_tls_1_2_adds_suites_a_version_and_three_extensions() {
    let message = hello_bytes(config().with_min_version(ProtocolVersion::Tls12));
    let (head, exts) = split(&message);
    let base = split(&hello_bytes(config()));
    // the suites: TLS 1.3 first, then the TLS 1.2 defaults
    let suites_at = 2 + 32 + 1 + 32;
    let len = usize::from(u16::from_be_bytes([head[suites_at], head[suites_at + 1]]));
    let suites: Vec<u16> = head[suites_at + 2..suites_at + 2 + len]
        .chunks(2)
        .map(|p| u16::from_be_bytes([p[0], p[1]]))
        .collect();
    let mut want: Vec<u16> = CipherSuite::DEFAULT.iter().map(|s| s.code()).collect();
    want.extend([0xc02b, 0xc02f, 0xcca9, 0xcca8, 0xc02c, 0xc030]);
    assert_eq!(suites, want);
    let versions = exts.iter().find(|(t, _)| *t == 43).unwrap();
    assert_eq!(versions.1, [4, 3, 4, 3, 3]);
    // the same extensions in the same order, then three after ALPN
    let types: Vec<u16> = exts.iter().map(|(t, _)| *t).collect();
    let mut base_types: Vec<u16> = base.1.iter().map(|(t, _)| *t).collect();
    assert_eq!(base_types.last(), Some(&16));
    base_types.extend([0xff01, 23, 11]);
    assert_eq!(types, base_types);
    let tail: Vec<&[u8]> = exts[exts.len() - 3..].iter().map(|(_, d)| &d[..]).collect();
    assert_eq!(tail, [&[0][..], &[], &[1, 0]]);
}

#[test]
fn the_tls_1_2_suite_list_is_checked() {
    let c = config();
    assert_eq!(c.tls12_cipher_suites(), CipherSuite::DEFAULT_TLS12);
    assert_eq!(
        c.with_tls12_cipher_suites(&[]).err(),
        Some(Error::InvalidConfig)
    );
    let twice = [CipherSuite::EcdheRsaAes128GcmSha256; 2];
    assert_eq!(
        c.with_tls12_cipher_suites(&twice).err(),
        Some(Error::InvalidConfig)
    );
    let tls13 = [CipherSuite::Aes128GcmSha256];
    assert_eq!(
        c.with_tls12_cipher_suites(&tls13).err(),
        Some(Error::InvalidConfig)
    );
    const ONE: &[CipherSuite] = &[CipherSuite::EcdheRsaChaCha20Poly1305Sha256];
    let c = c
        .with_tls12_cipher_suites(ONE)
        .unwrap()
        .with_min_version(ProtocolVersion::Tls12);
    assert_eq!(c.tls12_cipher_suites(), ONE);
    let message = hello_bytes(c);
    assert!(message.windows(2).any(|w| w == [0xcc, 0xa8]));
    assert!(!message.windows(2).any(|w| w == [0xc0, 0x2b]));
}

/// A TLS 1.2 `ServerHello` for ECDHE_ECDSA_WITH_AES_128_GCM_SHA256.
fn server_hello_12() -> Vec<u8> {
    let mut head = vec![3, 3];
    head.extend_from_slice(&[0x5a; 32]);
    head.push(0);
    head.extend_from_slice(&[0xc0, 0x2b, 0]);
    join_typed(2, &head, &[(23, vec![]), (0xff01, vec![0])])
}

fn certificate() -> Vec<u8> {
    let mut entry = (CERT.len() as u32).to_be_bytes()[1..].to_vec();
    entry.extend_from_slice(CERT);
    let mut body = (entry.len() as u32).to_be_bytes()[1..].to_vec();
    body.extend_from_slice(&entry);
    let mut m = vec![11];
    m.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    m.extend_from_slice(&body);
    m
}

fn connect<'b>(
    config: ClientConfig<'static>,
    recv: &'b mut [u8],
    send: &'b mut [u8],
) -> Connection<'static, 'b, AcceptAll> {
    let hello = ClientHello::new(config, &mut entropy()).unwrap();
    let check = ServerCheck::new(AcceptAll, UnixTime::from_secs(1_800_000_000));
    let mut c = Connection::new(hello, check, CPU, recv, send).unwrap();
    let n = c.send_buf().len();
    c.send_ack(n).unwrap();
    c
}

#[test]
fn a_tls_1_2_server_hello_and_certificate_may_share_a_record() {
    let (mut recv, mut send) = ([0u8; 2 * MIN_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    let mut c = connect(
        config().with_min_version(ProtocolVersion::Tls12),
        &mut recv,
        &mut send,
    );
    assert_eq!(c.protocol_version(), None);
    let mut both = server_hello_12();
    both.extend_from_slice(&certificate());
    feed(&mut c, &plain_record(22, &both)).unwrap();
    assert_eq!(c.protocol_version(), Some(ProtocolVersion::Tls12));
    assert_eq!(
        c.cipher_suite(),
        Some(CipherSuite::EcdheEcdsaAes128GcmSha256)
    );
    assert!(c.is_handshaking());
    assert!(c.send_buf().is_empty());
    // the server's ChangeCipherSpec before the client's keys exist
    assert_eq!(
        feed(&mut c, &plain_record(20, &[1])),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(c.send_buf()[HEADER_LEN..], [2, 10]);
}

#[test]
fn where_the_fork_refuses_tls_1_2() {
    let (mut recv, mut send) = ([0u8; 2 * MIN_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    // not offered: the TLS 1.3 reader refuses the version
    let mut c = connect(config(), &mut recv, &mut send);
    assert_eq!(
        feed(&mut c, &plain_record(22, &server_hello_12())),
        Err(Error::ProtocolVersion)
    );

    // a dummy change_cipher_spec before a TLS 1.2 ServerHello
    let (mut recv, mut send) = ([0u8; 2 * MIN_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    let mut c = connect(
        config().with_min_version(ProtocolVersion::Tls12),
        &mut recv,
        &mut send,
    );
    feed(&mut c, &plain_record(20, &[1])).unwrap();
    assert_eq!(
        feed(&mut c, &plain_record(22, &server_hello_12())),
        Err(Error::UnexpectedMessage)
    );

    // after a HelloRetryRequest, as for a TLS 1.3 client
    let (mut recv, mut send) = ([0u8; 2 * MIN_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    let mut c = connect(
        config().with_min_version(ProtocolVersion::Tls12),
        &mut recv,
        &mut send,
    );
    let mut head = vec![3, 3];
    head.extend_from_slice(&common::hex(
        "cf21ad74e59a6111be1d8c021e65b891c2a211167abb8c5e079e09e2c8a8339c",
    ));
    head.push(32);
    head.extend_from_slice(&[0x22; 32]);
    head.extend_from_slice(&[0x13, 0x01, 0]);
    let hrr = join_typed(2, &head, &[(43, vec![3, 4]), (51, vec![0, 0x17])]);
    feed(&mut c, &plain_record(22, &hrr)).unwrap();
    assert_eq!(
        feed(&mut c, &plain_record(22, &server_hello_12())),
        Err(Error::IllegalParameter)
    );
}

#[test]
fn a_tls_1_2_server_hello_with_another_message_behind_it_is_taken() {
    // a TLS 1.3 ServerHello must end its record; a TLS 1.2 one need not
    let (mut recv, mut send) = ([0u8; 2 * MIN_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    let mut c = connect(
        config().with_min_version(ProtocolVersion::Tls12),
        &mut recv,
        &mut send,
    );
    let mut record = server_hello_12();
    record.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(feed(&mut c, &plain_record(22, &record)), Ok(()));
}

#[test]
fn after_a_tls_1_2_server_hello_records_carry_version_0x0303() {
    let (mut recv, mut send) = ([0u8; 2 * MIN_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    let mut c = connect(
        config().with_min_version(ProtocolVersion::Tls12),
        &mut recv,
        &mut send,
    );
    feed(&mut c, &plain_record(22, &server_hello_12())).unwrap();
    let mut record = plain_record(22, &certificate());
    record[2] = 1;
    assert_eq!(feed(&mut c, &record), Err(Error::ProtocolVersion));
    assert_eq!(c.send_buf()[HEADER_LEN..], [2, 70]);
}

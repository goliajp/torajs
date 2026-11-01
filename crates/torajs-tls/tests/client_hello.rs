//! The `ClientHello` against RFC 8448 §3, and the checks on the client
//! configuration.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;

use std::collections::VecDeque;

use common::{hex, hex_array};
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{ClientConfig, ClientHello, DnsName};
use torajs_tls::codec::Reader;
use torajs_tls::record::HEADER_LEN;
use torajs_tls::{CipherSuite, Error, NamedGroup, SignatureScheme};

include!("data/rfc8448_s3.rs");

const CLIENT_RANDOM: &str = "cb34ecb1e78163ba1c38c6dacb196a6dffa21a8d9912ec18a2ef6283024dece7";
const CLIENT_X25519_PRIVATE: &str =
    "49af42ba7f7994852d713ef2784bcbcaa7911de26adc5642cb634540e7ea5005";
const CLIENT_X25519_PUBLIC: &str =
    "99381de560e4bd43d23d8e435a7dbafeb3c06e51c13cae4d5413691e529aaf2c";

/// RFC 8448 §3's `ClientHello` without the offers this crate does not
/// make, worked out from the trace text by a separate script that shares
/// no code with the crate or with the rewriting below.
const TRACE_HELLO_AS_SENT: &str = "\
    0100008f0303cb34ecb1e78163ba1c38c6dacb196a6dffa21a8d9912ec18a2ef6283024dece7\
    000006130113031302010000600000000b0009000006736572766572000a00060004001d0017\
    003300260024001d002099381de560e4bd43d23d8e435a7dbafeb3c06e51c13cae4d5413691e\
    529aaf2c002b0003020304000d0012001004030503080408050806040105010601";

/// Hands out fixed bytes in order and records the size of every request.
struct Script {
    bytes: VecDeque<u8>,
    requests: Vec<usize>,
    fail_at: Option<usize>,
}

impl Script {
    fn new(parts: &[&[u8]]) -> Self {
        Script {
            bytes: parts.concat().into(),
            requests: Vec::new(),
            fail_at: None,
        }
    }
}

impl EntropySource for Script {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        if self.fail_at == Some(self.requests.len()) {
            return Err(EntropyError);
        }
        self.requests.push(buf.len());
        for b in buf {
            *b = self.bytes.pop_front().ok_or(EntropyError)?;
        }
        Ok(())
    }
}

/// One extension of a `ClientHello`: its type and its data.
type Ext = (u16, Vec<u8>);

/// Splits a `ClientHello` handshake message into the part before the
/// extensions and the extensions.
fn split(message: &[u8]) -> (Vec<u8>, Vec<Ext>) {
    let mut r = Reader::new(message);
    assert_eq!(r.read_u8().unwrap(), 1);
    let body = r.read_u24_prefixed().unwrap();
    r.finish().unwrap();
    let mut r = Reader::new(body);
    r.read_bytes(2 + 32).unwrap();
    r.read_u8_prefixed().unwrap();
    r.read_u16_prefixed().unwrap();
    r.read_u8_prefixed().unwrap();
    let head_len = body.len() - r.remaining();
    let mut exts = Reader::new(r.read_u16_prefixed().unwrap());
    r.finish().unwrap();
    let mut out = Vec::new();
    while !exts.is_empty() {
        let ty = exts.read_u16().unwrap();
        out.push((ty, exts.read_u16_prefixed().unwrap().to_vec()));
    }
    (body[..head_len].to_vec(), out)
}

/// The inverse of [`split`].
fn join(head: &[u8], exts: &[Ext]) -> Vec<u8> {
    let mut ext_bytes = Vec::new();
    for (ty, data) in exts {
        ext_bytes.extend_from_slice(&ty.to_be_bytes());
        ext_bytes.extend_from_slice(&(data.len() as u16).to_be_bytes());
        ext_bytes.extend_from_slice(data);
    }
    let mut body = head.to_vec();
    body.extend_from_slice(&(ext_bytes.len() as u16).to_be_bytes());
    body.extend_from_slice(&ext_bytes);
    let mut message = vec![1];
    message.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    message.extend_from_slice(&body);
    message
}

/// Keeps the two-byte entries of a `uint16`-prefixed list that `keep`
/// accepts; returns the new list and the dropped entries.
fn filter_u16_list(data: &[u8], keep: impl Fn(u16) -> bool) -> (Vec<u8>, Vec<u16>) {
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed().unwrap();
    r.finish().unwrap();
    let (mut kept, mut dropped) = (Vec::new(), Vec::new());
    for pair in list.chunks(2) {
        let code = u16::from_be_bytes([pair[0], pair[1]]);
        if keep(code) {
            kept.extend_from_slice(pair);
        } else {
            dropped.push(code);
        }
    }
    let mut out = (kept.len() as u16).to_be_bytes().to_vec();
    out.extend_from_slice(&kept);
    (out, dropped)
}

fn trace_config() -> ClientConfig<'static> {
    ClientConfig::new()
        .with_server_name(DnsName::new("server").unwrap())
        .with_middlebox_compatibility(false)
}

fn trace_hello() -> ClientHello<'static> {
    let mut entropy = Script::new(&[&hex(CLIENT_RANDOM), &hex(CLIENT_X25519_PRIVATE)]);
    let hello = ClientHello::new(trace_config(), &mut entropy).unwrap();
    assert_eq!(entropy.requests, [32, 32]);
    assert!(entropy.bytes.is_empty());
    hello
}

/// RFC 8448 §3's `ClientHello` is the one this crate sends with the same
/// random values, server name "server" and an empty `legacy_session_id`,
/// once the trace's offers this crate does not make are taken out: four
/// extensions, seven of its nine groups and seven of its fifteen
/// signature schemes. Everything else matches byte for byte, in the
/// trace's order.
#[test]
fn rfc8448_client_hello() {
    let hello = trace_hello();
    assert_eq!(hello.random(), &hex_array(CLIENT_RANDOM));
    assert_eq!(hello.x25519_public_key(), hex_array(CLIENT_X25519_PUBLIC));
    assert_eq!(hello.legacy_session_id(), b"");

    let mut out = [0u8; 512];
    let len = hello.encode(&mut out).unwrap();
    let ours = &out[..len];

    let (head, trace_exts) = split(&hex(CLIENT_HELLO_PAYLOAD));
    let mut dropped_exts = Vec::new();
    let mut dropped_groups = Vec::new();
    let mut dropped_schemes = Vec::new();
    let mut expected_exts = Vec::new();
    for (ty, data) in trace_exts {
        match ty {
            // supported_groups
            0x000a => {
                let (list, dropped) =
                    filter_u16_list(&data, |c| NamedGroup::from_code(c).is_some());
                dropped_groups = dropped;
                expected_exts.push((ty, list));
            }
            // signature_algorithms
            0x000d => {
                let (list, dropped) =
                    filter_u16_list(&data, |c| SignatureScheme::from_code(c).is_some());
                dropped_schemes = dropped;
                expected_exts.push((ty, list));
            }
            // server_name, key_share, supported_versions, as they are
            0x0000 | 0x0033 | 0x002b => expected_exts.push((ty, data)),
            _ => dropped_exts.push(ty),
        }
    }
    // renegotiation_info, session_ticket, psk_key_exchange_modes,
    // record_size_limit
    assert_eq!(dropped_exts, [0xff01, 0x0023, 0x002d, 0x001c]);
    // secp384r1, secp521r1, ffdhe2048..ffdhe8192
    assert_eq!(
        dropped_groups,
        [0x0018, 0x0019, 0x0100, 0x0101, 0x0102, 0x0103, 0x0104]
    );
    // ecdsa_secp521r1_sha512, ecdsa_sha1, rsa_pkcs1_sha1 and the DSA schemes
    assert_eq!(
        dropped_schemes,
        [0x0603, 0x0203, 0x0201, 0x0402, 0x0502, 0x0602, 0x0202]
    );
    assert_eq!(ours, join(&head, &expected_exts));
    // the same message, worked out by hand from the trace
    assert_eq!(ours, hex(TRACE_HELLO_AS_SENT));

    // the parts this crate does send come out in the trace's order
    let (our_head, our_exts) = split(ours);
    assert_eq!(our_head, head);
    let types: Vec<u16> = our_exts.iter().map(|(t, _)| *t).collect();
    assert_eq!(types, [0x0000, 0x000a, 0x0033, 0x002b, 0x000d]);
}

#[test]
fn rfc8448_client_hello_record() {
    let hello = trace_hello();
    let mut message = [0u8; 512];
    let message_len = hello.encode(&mut message).unwrap();
    let mut record = [0u8; 512];
    let len = hello.encode_record(&mut record).unwrap();
    assert_eq!(len, HEADER_LEN + message_len);
    let trace = hex(CLIENT_HELLO_RECORD);
    // the trace's header, with this message's length
    assert_eq!(record[..3], trace[..3]);
    assert_eq!(record[3..5], (message_len as u16).to_be_bytes());
    assert_eq!(record[HEADER_LEN..len], message[..message_len]);
}

#[test]
fn middlebox_compatibility_draws_a_session_id() {
    let random = [0x11; 32];
    let session_id = [0x22; 32];
    let key = hex(CLIENT_X25519_PRIVATE);
    let mut entropy = Script::new(&[&random, &session_id, &key]);
    let config = trace_config().with_middlebox_compatibility(true);
    let hello = ClientHello::new(config, &mut entropy).unwrap();
    assert_eq!(entropy.requests, [32, 32, 32]);
    assert_eq!(hello.random(), &random);
    assert_eq!(hello.legacy_session_id(), session_id);
    assert_eq!(hello.x25519_public_key(), hex_array(CLIENT_X25519_PUBLIC));

    let mut out = [0u8; 512];
    let len = hello.encode(&mut out).unwrap();
    let (head, _) = split(&out[..len]);
    assert_eq!(head[2 + 32], 32);
    assert_eq!(head[2 + 32 + 1..2 + 32 + 1 + 32], session_id);
    // the compatibility mode adds exactly the 32 bytes
    assert_eq!(len, trace_len() + 32);
    // encoding again gives the same bytes
    let mut again = [0u8; 512];
    assert_eq!(hello.encode(&mut again), Ok(len));
    assert_eq!(out, again);
}

fn trace_len() -> usize {
    trace_hello().encode(&mut [0u8; 512]).unwrap()
}

#[test]
fn a_failing_entropy_source_fails_the_hello() {
    for (compat, draws) in [(false, 2), (true, 3)] {
        for fail_at in 0..draws {
            let mut entropy = Script::new(&[&[0x33; 96]]);
            entropy.fail_at = Some(fail_at);
            let config = ClientConfig::new().with_middlebox_compatibility(compat);
            let err = ClientHello::new(config, &mut entropy).unwrap_err();
            assert_eq!(err, Error::EntropyFailed);
            assert_eq!(err.alert(), None);
        }
    }
}

#[test]
fn small_buffers_are_refused() {
    let hello = trace_hello();
    let len = trace_len();
    for n in 0..len {
        assert_eq!(
            hello.encode(&mut vec![0u8; n]),
            Err(Error::BufferTooSmall),
            "{n}"
        );
    }
    for n in 0..HEADER_LEN + len {
        assert_eq!(
            hello.encode_record(&mut vec![0u8; n]),
            Err(Error::BufferTooSmall),
            "{n}"
        );
    }
    assert_eq!(hello.encode(&mut vec![0u8; len]), Ok(len));
    assert_eq!(
        hello.encode_record(&mut vec![0u8; HEADER_LEN + len]),
        Ok(HEADER_LEN + len)
    );
}

fn hello_with(config: ClientConfig<'_>) -> Vec<u8> {
    let hello = ClientHello::new(config, &mut Script::new(&[&[0x44; 96]])).unwrap();
    let mut out = vec![0u8; 1 << 17];
    let len = hello.encode(&mut out).unwrap();
    out.truncate(len);
    out
}

fn extension(message: &[u8], ty: u16) -> Option<Vec<u8>> {
    split(message)
        .1
        .into_iter()
        .find(|(t, _)| *t == ty)
        .map(|(_, data)| data)
}

#[test]
fn alpn_is_sent_last_when_configured() {
    const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];
    let message = hello_with(trace_config().with_alpn(ALPN).unwrap());
    let (_, exts) = split(&message);
    assert_eq!(
        exts.last().unwrap(),
        &(0x0010, hex("000c 02 6832 08 687474702f312e31"))
    );
    assert_eq!(extension(&hello_with(trace_config()), 0x0010), None);
    // an empty list sends no extension
    let none = trace_config().with_alpn(&[]).unwrap();
    assert_eq!(extension(&hello_with(none), 0x0010), None);
}

#[test]
fn bad_alpn_lists_are_refused() {
    let long = [b'a'; 256];
    let bad: [&[&[u8]]; 3] = [&[b""], &[b"h2", &long], &[b"h2", b"h3", b"h2"]];
    for list in bad {
        assert_eq!(
            ClientConfig::new().with_alpn(list),
            Err(Error::InvalidConfig)
        );
    }
    assert!(ClientConfig::new().with_alpn(&[&long[..255]]).is_ok());
    // 257 distinct names of 255 bytes: 65,792 bytes, over the prefix
    let names: Vec<Vec<u8>> = (0..257u16)
        .map(|i| {
            let mut n = vec![b'x'; 255];
            n[..2].copy_from_slice(&i.to_be_bytes());
            n
        })
        .collect();
    let refs: Vec<&[u8]> = names.iter().map(|n| &n[..]).collect();
    assert_eq!(
        ClientConfig::new().with_alpn(&refs),
        Err(Error::InvalidConfig)
    );
    // 256 of them do not fit their own prefix (65,536 > 65,535)...
    assert_eq!(
        ClientConfig::new().with_alpn(&refs[..256]),
        Err(Error::InvalidConfig)
    );
    // ...255 and one of 254 bytes fill it exactly, but leave no room for
    // the rest of the extensions
    let last = [b'y'; 254];
    let mut full = refs[..255].to_vec();
    full.push(&last);
    let config = ClientConfig::new().with_alpn(&full).unwrap();
    let hello = ClientHello::new(config, &mut Script::new(&[&[0x44; 96]])).unwrap();
    let mut out = vec![0u8; 1 << 17];
    assert_eq!(hello.encode(&mut out), Err(Error::MessageTooLong));
    // a message that fits its own prefixes but not one record
    let config = ClientConfig::new().with_alpn(&refs[..80]).unwrap();
    let hello = ClientHello::new(config, &mut Script::new(&[&[0x44; 96]])).unwrap();
    let len = hello.encode(&mut out).unwrap();
    assert!(len > 1 << 14);
    assert_eq!(hello.encode_record(&mut out), Err(Error::MessageTooLong));
}

#[test]
fn suites_and_schemes_are_sent_in_the_configured_order() {
    let suites = [CipherSuite::Aes256GcmSha384, CipherSuite::Aes128GcmSha256];
    let schemes = [SignatureScheme::RsaPssRsaeSha256];
    let config = trace_config()
        .with_cipher_suites(&suites)
        .unwrap()
        .with_signature_schemes(&schemes)
        .unwrap();
    let message = hello_with(config);
    let (head, _) = split(&message);
    assert_eq!(head[2 + 32 + 1..2 + 32 + 1 + 6], hex("0004 1302 1301"));
    assert_eq!(extension(&message, 0x000d), Some(hex("0002 0804")));
    assert_eq!(extension(&message, 0x000a), Some(hex("0004 001d 0017")));
    assert_eq!(extension(&message, 0x002b), Some(hex("02 0304")));
    // no name, no server_name
    let anonymous = hello_with(ClientConfig::new());
    assert_eq!(extension(&anonymous, 0x0000), None);
}

#[test]
fn the_sni_extension_carries_the_name() {
    let config = ClientConfig::new().with_server_name(DnsName::new("example.com.").unwrap());
    assert_eq!(
        extension(&hello_with(config), 0x0000),
        Some(hex("000e 00 000b 6578616d706c652e636f6d"))
    );
}

#[test]
fn debug_shows_no_random_values() {
    let hello = trace_hello();
    let printed = format!("{hello:?}");
    assert!(printed.starts_with("ClientHello { config: ClientConfig {"));
    assert!(printed.ends_with(", .. }"));
    // the random, as Debug would print its first bytes
    assert!(!printed.contains("203, 52, 236"));
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<ClientConfig<'static>>();
    check::<ClientHello<'static>>();
    check::<DnsName<'static>>();
    check::<NamedGroup>();
    check::<SignatureScheme>();
}

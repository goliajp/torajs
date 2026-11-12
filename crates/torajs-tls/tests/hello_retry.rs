//! The `HelloRetryRequest` of RFC 8448 §5 (X25519 offered, P-256
//! asked for), the second `ClientHello`, the transcript with its
//! synthetic `message_hash`, and every check on a retry request.

// the trace data is shared with other test crates; this one uses part of it
#![allow(dead_code)]

mod common;

use common::{Ext, Script, filter_u16_list, hex, hex_array, join, join_typed, split};
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_crypto::{p256, p384};
use torajs_tls::client::{
    ClientConfig, ClientHello, DnsName, HelloRetryRequest, ServerHello, ServerHelloMessage,
};
use torajs_tls::key_schedule::{EarlySecret, Transcript};
use torajs_tls::{AlertDescription, CipherSuite, Error, NamedGroup, SignatureScheme};

include!("data/rfc8448_s5.rs");

const CLIENT_RANDOM: &str = "b0b1c5a5aa37c5919f2ed1d5c6fff7fcb7849716945a2b8cee9258a346677b6f";

/// The seed drawn for the P-256 key, and what an independent script
/// (pure Python affine arithmetic, sharing no code with the crate)
/// derives from it: the public key, and the shared secret with the
/// trace's server key.
const P256_SEED: [u8; 32] = [0x5e; 32];
const OUR_P256_PUBLIC: &str = "\
    04e6d1138969706131f173ebedb297ccdc0439f0607d971174f6e4a5e5e58173\
    3e986a9ca40b92f6de951991ef02644c7763bd9d685f1259b2c7fa4836ea0d10ff";
const OUR_SHARED_WITH_TRACE_SERVER: &str =
    "d29cd4943c28b3bd256a7069b38e34fc4caf97181839525396dbded1d29d4b3a";

fn trace_config() -> ClientConfig<'static> {
    ClientConfig::new()
        .with_server_name(DnsName::new("server").unwrap())
        .with_middlebox_compatibility(false)
}

fn trace_hello() -> ClientHello<'static> {
    let mut entropy = Script::new(&[&hex(CLIENT_RANDOM), &hex(CLIENT_X25519_PRIVATE), &P256_SEED]);
    let hello = ClientHello::new(trace_config(), &mut entropy).unwrap();
    assert_eq!(entropy.requests, [32, 32, 32]);
    hello
}

fn parse_retry(message: &[u8]) -> HelloRetryRequest<'_> {
    match ServerHelloMessage::parse(message).unwrap() {
        ServerHelloMessage::HelloRetryRequest(r) => r,
        other => panic!("{other:?}"),
    }
}

fn parse_server_hello(message: &[u8]) -> ServerHello<'_> {
    match ServerHelloMessage::parse(message).unwrap() {
        ServerHelloMessage::ServerHello(sh) => sh,
        other => panic!("{other:?}"),
    }
}

/// A trace `ClientHello` without the offers this crate does not make,
/// its key share replaced by `key_share` when given.
fn as_this_crate_sends(trace: &str, key_share: Option<Vec<u8>>) -> Vec<u8> {
    let (head, exts) = split(&hex(trace));
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    for (ty, data) in exts {
        match ty {
            0x000a => kept.push((
                ty,
                filter_u16_list(&data, |c| NamedGroup::from_code(c).is_some()).0,
            )),
            0x000d => kept.push((
                ty,
                filter_u16_list(&data, |c| SignatureScheme::from_code(c).is_some()).0,
            )),
            0x0033 => kept.push((ty, key_share.clone().unwrap_or(data))),
            0x0000 | 0x002b | 0x002c | 0x001c => kept.push((ty, data)),
            _ => dropped.push(ty),
        }
    }
    // renegotiation_info, psk_key_exchange_modes and, in the second
    // message, padding
    assert!(dropped.starts_with(&[0xff01, 0x002d]), "{dropped:x?}");
    join(&head, &kept)
}

#[test]
fn rfc8448_first_client_hello() {
    let hello = trace_hello();
    assert_eq!(hello.x25519_public_key(), hex_array(CLIENT_X25519_PUBLIC));
    let mut out = [0u8; 512];
    let len = hello.encode(&mut out).unwrap();
    assert_eq!(out[..len], as_this_crate_sends(CLIENT_HELLO1, None));
}

#[test]
fn rfc8448_retry_request_and_second_client_hello() {
    let retry_bytes = hex(RETRY_REQUEST);
    let retry = parse_retry(&retry_bytes);
    assert_eq!(retry.legacy_session_id_echo(), b"");
    assert_eq!(retry.cipher_suite(), CipherSuite::Aes128GcmSha256);
    assert_eq!(retry.selected_group(), Some(NamedGroup::Secp256r1));
    let cookie = retry.cookie().unwrap();
    assert_eq!(cookie.len(), 0x72);
    assert_eq!(cookie[..4], hex("71dcd04b"));

    let mut hello = trace_hello();
    let mut first = [0u8; 512];
    let first_len = hello.encode(&mut first).unwrap();
    let mut second = [0u8; 512];
    let len = hello.retry(&retry, &mut second).unwrap();
    let second = &second[..len];

    // the trace's second message, as this crate sends it, with this
    // client's P-256 share in place of the trace's
    let mut share = hex("0045 0017 0041");
    share.extend_from_slice(&hex(OUR_P256_PUBLIC));
    assert_eq!(second, as_this_crate_sends(CLIENT_HELLO2, Some(share)));
    // and the trace's own share has the trace's key, as a check on the
    // rewriting above
    let (_, trace_exts) = split(&hex(CLIENT_HELLO2));
    let trace_share = &trace_exts.iter().find(|(t, _)| *t == 0x0033).unwrap().1;
    assert_eq!(trace_share[6..], hex(CLIENT_P256_PUBLIC));

    // only the key share changes and the cookie is added
    let (head1, exts1) = split(&first[..first_len]);
    let (head2, exts2) = split(second);
    assert_eq!(head1, head2);
    let types: Vec<u16> = exts2.iter().map(|(t, _)| *t).collect();
    assert_eq!(
        types,
        [0x0000, 0x000a, 0x0033, 0x002b, 0x000d, 0x002c, 0x001c]
    );
    for a in exts1.iter().filter(|e| e.0 != 0x0033) {
        assert!(exts2.contains(a), "{:04x} changed", a.0);
    }

    // the first message encodes as before
    let mut again = [0u8; 512];
    assert_eq!(hello.encode(&mut again), Ok(first_len));
    assert_eq!(again, first);
}

#[test]
fn rfc8448_server_hello_after_retry() {
    let retry_bytes = hex(RETRY_REQUEST);
    let mut hello = trace_hello();
    hello
        .retry(&parse_retry(&retry_bytes), &mut [0u8; 512])
        .unwrap();
    let sh_bytes = hex(SERVER_HELLO);
    let sh = parse_server_hello(&sh_bytes);
    assert_eq!(sh.cipher_suite(), CipherSuite::Aes128GcmSha256);
    assert_eq!(sh.key_share().group(), NamedGroup::Secp256r1);
    assert_eq!(sh.key_share().key_exchange(), hex(SERVER_P256_PUBLIC));

    // this client's key is not the trace's, so its secret is not either;
    // it is what the independent script computes
    let shared = hello.agree(&sh).unwrap();
    assert_eq!(
        shared.as_bytes(),
        hex_array::<32>(OUR_SHARED_WITH_TRACE_SERVER)
    );

    // the trace's own secret, from the trace's client key
    let trace_key = p256::SecretKey::from_bytes(&hex_array(CLIENT_P256_PRIVATE)).unwrap();
    let server = p256::PublicKey::from_sec1(&hex(SERVER_P256_PUBLIC)).unwrap();
    let trace_shared = trace_key.agree(&server);
    assert_eq!(trace_shared.as_bytes()[..], hex(ECDHE_SHARED_SECRET));

    // the transcript of §4.4.1 over the trace's messages
    let mut transcript = Transcript::<Sha256>::after_retry(&hex(CLIENT_HELLO1));
    transcript.update(&retry_bytes);
    transcript.update(&hex(CLIENT_HELLO2));
    transcript.update(&sh_bytes);
    let hello_hash = transcript.hash();
    assert_eq!(hello_hash, hex_array(HELLO_HASH));

    let hs = EarlySecret::<Sha256>::new().into_handshake_secret(trace_shared.as_bytes());
    assert_eq!(hs.as_bytes(), hex(HANDSHAKE_SECRET));
    let client = hs.client_handshake_traffic_secret(&hello_hash);
    let server = hs.server_handshake_traffic_secret(&hello_hash);
    assert_eq!(client.as_bytes(), hex(CLIENT_HS_TRAFFIC));
    assert_eq!(server.as_bytes(), hex(SERVER_HS_TRAFFIC));
}

#[test]
fn the_synthetic_message_has_the_hash_length() {
    use torajs_crypto::Digest;
    let ch = hex(CLIENT_HELLO1);
    let mut synthetic = vec![254, 0, 0, 48];
    synthetic.extend_from_slice(&Sha384::digest(&ch));
    assert_eq!(
        Transcript::<Sha384>::after_retry(&ch).hash(),
        Sha384::digest(&synthetic)
    );
    assert_eq!(Transcript::<Sha256>::new().hash(), Sha256::digest(b""));
    assert_eq!(Transcript::<Sha256>::default().hash(), Sha256::digest(b""));
}

/// The trace's retry request with the extensions changed by `change`.
fn retry_with(change: impl FnOnce(&mut Vec<u8>, &mut Vec<Ext>)) -> Vec<u8> {
    let (mut head, mut exts) = split(&hex(RETRY_REQUEST));
    change(&mut head, &mut exts);
    join_typed(2, &head, &exts)
}

const KEY_SHARE: u16 = 0x0033;
const COOKIE: u16 = 0x002c;

#[track_caller]
fn retry_refused(hello: &mut ClientHello<'_>, message: &[u8], error: Error) {
    let err = hello
        .retry(&parse_retry(message), &mut [0u8; 1024])
        .unwrap_err();
    assert_eq!(err, error);
}

#[test]
fn a_second_retry_request_is_unexpected() {
    let message = hex(RETRY_REQUEST);
    let mut hello = trace_hello();
    hello
        .retry(&parse_retry(&message), &mut [0u8; 512])
        .unwrap();
    retry_refused(&mut hello, &message, Error::UnexpectedMessage);
    assert_eq!(
        Error::UnexpectedMessage.alert(),
        Some(AlertDescription::UnexpectedMessage)
    );
}

#[test]
fn a_retry_request_must_change_the_client_hello() {
    // X25519 already has a share
    let x25519 = retry_with(|_, e| e[0].1 = hex("001d"));
    retry_refused(&mut trace_hello(), &x25519, Error::IllegalParameter);
    // no group to change to, no cookie
    let nothing = retry_with(|_, e| e.retain(|(t, _)| *t == 0x002b));
    retry_refused(&mut trace_hello(), &nothing, Error::IllegalParameter);
    // a cookie alone is a change: the second message keeps its X25519 share
    let cookie_only = retry_with(|_, e| e.retain(|(t, _)| *t != KEY_SHARE));
    let mut hello = trace_hello();
    let mut out = [0u8; 512];
    let len = hello.retry(&parse_retry(&cookie_only), &mut out).unwrap();
    let (_, exts) = split(&out[..len]);
    let share = &exts.iter().find(|(t, _)| *t == KEY_SHARE).unwrap().1;
    assert_eq!(share[2..4], hex("001d"));
    assert!(exts.iter().any(|(t, _)| *t == COOKIE));
    // and the ServerHello must then be in X25519
    let x25519_sh = {
        let mut sh = hex("020000560303");
        sh.extend_from_slice(&[0x5a; 32]);
        sh.extend_from_slice(&hex("00 1301 00 002e 0033 0024 001d 0020"));
        sh.extend_from_slice(&[9; 32]);
        sh.extend_from_slice(&hex("002b 0002 0304"));
        sh
    };
    assert!(hello.agree(&parse_server_hello(&x25519_sh)).is_ok());
    // a group with no share and no cookie: a group change alone counts
    let group_only = retry_with(|_, e| e.retain(|(t, _)| *t != COOKIE));
    let mut out = [0u8; 512];
    let len = trace_hello()
        .retry(&parse_retry(&group_only), &mut out)
        .unwrap();
    let (_, exts) = split(&out[..len]);
    assert!(!exts.iter().any(|(t, _)| *t == COOKIE));
}

#[test]
fn a_retry_request_must_answer_this_client_hello() {
    // an echo of a session id that was not sent
    let echo = retry_with(|h, _| {
        h[34] = 32;
        h.splice(35..35, [0x77; 32]);
    });
    retry_refused(&mut trace_hello(), &echo, Error::IllegalParameter);
    // a suite that was not offered
    let config = trace_config()
        .with_cipher_suites(&[CipherSuite::ChaCha20Poly1305Sha256])
        .unwrap();
    let mut chacha_only = ClientHello::new(config, &mut Script::new(&[&[0x44; 128]])).unwrap();
    retry_refused(
        &mut chacha_only,
        &hex(RETRY_REQUEST),
        Error::IllegalParameter,
    );
}

#[test]
fn retry_request_fields_are_checked_when_parsed() {
    // secp521r1, never offered by this crate
    let p521 = retry_with(|_, e| e[0].1 = hex("0019"));
    assert_eq!(
        ServerHelloMessage::parse(&p521),
        Err(Error::IllegalParameter)
    );
    // selected_group with a trailing byte; an empty cookie
    let long_group = retry_with(|_, e| e[0].1 = hex("001700"));
    assert_eq!(
        ServerHelloMessage::parse(&long_group),
        Err(Error::DecodeError)
    );
    let empty_cookie = retry_with(|_, e| e[1].1 = hex("0000"));
    assert_eq!(
        ServerHelloMessage::parse(&empty_cookie),
        Err(Error::DecodeError)
    );
    // pre_shared_key, never offered; signature_algorithms, misplaced
    let psk = retry_with(|_, e| e.push((0x0029, hex("0000"))));
    assert_eq!(
        ServerHelloMessage::parse(&psk),
        Err(Error::UnsupportedExtension)
    );
    let sigalgs = retry_with(|_, e| e.push((0x000d, hex("0002 0403"))));
    assert_eq!(
        ServerHelloMessage::parse(&sigalgs),
        Err(Error::IllegalParameter)
    );
    // a retry request still needs supported_versions = TLS 1.3
    let no_versions = retry_with(|_, e| e.retain(|(t, _)| *t != 0x002b));
    assert_eq!(
        ServerHelloMessage::parse(&no_versions),
        Err(Error::ProtocolVersion)
    );
}

#[test]
fn the_server_hello_must_match_the_retry_request() {
    let retry_bytes = hex(RETRY_REQUEST);
    let mut hello = trace_hello();
    hello
        .retry(&parse_retry(&retry_bytes), &mut [0u8; 512])
        .unwrap();
    let (head, exts) = split(&hex(SERVER_HELLO));
    let check = |head: &[u8], exts: &[Ext]| {
        let message = join_typed(2, head, exts);
        hello.agree(&parse_server_hello(&message)).map(|_| ())
    };
    assert_eq!(check(&head, &exts), Ok(()));
    // another offered suite than the one the retry request named
    let mut other_suite = head.clone();
    other_suite[35..37].copy_from_slice(&[0x13, 0x03]);
    assert_eq!(check(&other_suite, &exts), Err(Error::IllegalParameter));
    // an X25519 share after P-256 was asked for
    let mut x25519 = exts.clone();
    x25519[0].1 = hex("001d 0020");
    x25519[0].1.extend_from_slice(&[9; 32]);
    assert_eq!(check(&head, &x25519), Err(Error::IllegalParameter));
    // a compressed point, a point off the curve, the wrong length
    let point = hex(SERVER_P256_PUBLIC);
    let mut compressed = hex("0017 0021");
    compressed.push(2 + (point[64] & 1));
    compressed.extend_from_slice(&point[1..33]);
    let mut off_curve = hex("0017 0041");
    off_curve.extend_from_slice(&point);
    off_curve[4 + 64] ^= 1;
    let mut short = hex("0017 0040");
    short.extend_from_slice(&point[..64]);
    for share in [compressed, off_curve, short] {
        let mut bad = exts.clone();
        bad[0].1 = share;
        assert_eq!(check(&head, &bad), Err(Error::IllegalParameter));
    }
}

#[test]
fn a_small_buffer_leaves_the_retry_request_unanswered() {
    let message = hex(RETRY_REQUEST);
    let retry = parse_retry(&message);
    let mut hello = trace_hello();
    let mut full = [0u8; 512];
    let len = trace_hello().retry(&retry, &mut full).unwrap();
    for n in [0, 4, len - 1] {
        assert_eq!(
            hello.retry(&retry, &mut vec![0u8; n]),
            Err(Error::BufferTooSmall)
        );
    }
    let mut out = [0u8; 512];
    assert_eq!(hello.retry(&retry, &mut out), Ok(len));
    assert_eq!(out, full);
}

#[test]
fn the_p256_key_is_drawn_before_and_derived_from_its_seed() {
    // the seed is the last of the draws, after the X25519 key
    let mut entropy = Script::new(&[&[1; 32], &[2; 32], &[3; 32], &P256_SEED]);
    let config = trace_config().with_middlebox_compatibility(true);
    let hello = ClientHello::new(config, &mut entropy).unwrap();
    assert_eq!(entropy.requests, [32, 32, 32, 32]);
    let mut hello = hello;
    let mut out = [0u8; 512];
    let echo = retry_with(|h, _| {
        h[34] = 32;
        h.splice(35..35, [2; 32]);
    });
    let len = hello.retry(&parse_retry(&echo), &mut out).unwrap();
    let (_, exts) = split(&out[..len]);
    let share = &exts.iter().find(|(t, _)| *t == KEY_SHARE).unwrap().1;
    assert_eq!(share[6..], hex(OUR_P256_PUBLIC));
    // a different seed gives a different key
    let mut other = ClientHello::new(
        trace_config(),
        &mut Script::new(&[&[1; 32], &[3; 32], &[4; 32]]),
    )
    .unwrap();
    let len = other
        .retry(&parse_retry(&hex(RETRY_REQUEST)), &mut out)
        .unwrap();
    let (_, exts) = split(&out[..len]);
    let share = &exts.iter().find(|(t, _)| *t == KEY_SHARE).unwrap().1;
    assert_ne!(share[6..], hex(OUR_P256_PUBLIC));
}

#[test]
fn a_retry_to_p384_sends_a_p384_share() {
    let request = retry_with(|_, e| e[0].1 = hex("0018"));
    let mut hello = trace_hello();
    let mut out = [0u8; 512];
    let len = hello.retry(&parse_retry(&request), &mut out).unwrap();
    let (_, exts) = split(&out[..len]);
    let share = &exts.iter().find(|(t, _)| *t == KEY_SHARE).unwrap().1;
    // one KeyShareEntry: secp384r1 and a 97-byte uncompressed point
    assert_eq!(share[..6], hex("0065 0018 0061"));
    assert_eq!(share.len(), 6 + p384::UNCOMPRESSED_LEN);
    let ours = p384::PublicKey::from_sec1(&share[6..]).unwrap();

    // a ServerHello with a P-384 share: both sides agree on 48 bytes
    let server = p384::SecretKey::from_bytes(&[0x3c; 48]).unwrap();
    let mut sh = hex("020000970303");
    sh.extend_from_slice(&[0x5a; 32]);
    sh.extend_from_slice(&hex("00 1301 00 006f 0033 0065 0018 0061"));
    sh.extend_from_slice(&server.public_key().to_sec1_uncompressed());
    sh.extend_from_slice(&hex("002b 0002 0304"));
    let shared = hello.agree(&parse_server_hello(&sh)).unwrap();
    assert_eq!(shared.as_bytes(), server.agree(&ours).as_bytes());

    // the share is derived from the seed: the same request gives it again
    let mut again = [0u8; 512];
    let again_len = trace_hello()
        .retry(&parse_retry(&request), &mut again)
        .unwrap();
    assert_eq!(again[..again_len], out[..len]);
}

#[test]
fn a_retry_to_a_group_not_offered_is_refused() {
    let config = trace_config()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap();
    let mut entropy = Script::new(&[&hex(CLIENT_RANDOM), &hex(CLIENT_X25519_PRIVATE), &P256_SEED]);
    let mut hello = ClientHello::new(config, &mut entropy).unwrap();
    let request = retry_with(|_, e| e[0].1 = hex("0018"));
    retry_refused(&mut hello, &request, Error::IllegalParameter);
}

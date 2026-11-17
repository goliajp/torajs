//! The key schedule against RFC 8448 §3, value by value, and against
//! SHA-384 values computed with an independent HKDF implementation.

// the trace data is shared with rfc8448.rs; each test crate uses part of it
#![allow(dead_code)]

mod common;

use common::{hex, hex_array};
use torajs_crypto::Digest;
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_tls::CipherSuite;
use torajs_tls::Error;
use torajs_tls::key_schedule::{
    ApplicationTrafficSecret, EarlySecret, FinishedKey, HandshakeSecret, HandshakeTrafficSecret,
    MasterSecret, Suite, TrafficKey,
};
use torajs_tls::record::{AeadAlgorithm, ContentType};

include!("data/rfc8448_s3.rs");
include!("data/rfc8448_s3_keys.rs");

const FINISHED_MSG_LEN: usize = 4 + 32;

/// Transcript-Hash over the concatenated handshake messages (§4.4.1).
fn transcript(messages: &[&str]) -> [u8; 32] {
    let mut h = Sha256::new();
    for m in messages {
        h.update(&hex(m));
    }
    h.finish()
}

fn handshake() -> HandshakeSecret<Sha256> {
    let early = EarlySecret::<Sha256>::new();
    assert_eq!(early.as_bytes(), hex(EARLY_SECRET));
    let hs = early.into_handshake_secret(&hex(ECDHE_SHARED_SECRET));
    assert_eq!(hs.as_bytes(), hex(HANDSHAKE_SECRET));
    hs
}

fn master() -> MasterSecret<Sha256> {
    let ms = handshake().into_master_secret();
    assert_eq!(ms.as_bytes(), hex(MASTER_SECRET));
    ms
}

#[test]
fn transcript_hashes_of_the_trace_messages() {
    let hello = [CLIENT_HELLO_PAYLOAD, SERVER_HELLO_PAYLOAD];
    assert_eq!(transcript(&hello), hex_array(HELLO_HASH));
    let server_flight = [
        CLIENT_HELLO_PAYLOAD,
        SERVER_HELLO_PAYLOAD,
        SERVER_HS_PAYLOAD,
    ];
    assert_eq!(transcript(&server_flight), hex_array(SERVER_FINISHED_HASH));
    let all = [
        CLIENT_HELLO_PAYLOAD,
        SERVER_HELLO_PAYLOAD,
        SERVER_HS_PAYLOAD,
        CLIENT_FINISHED_PAYLOAD,
    ];
    assert_eq!(transcript(&all), hex_array(CLIENT_FINISHED_HASH));
}

#[test]
fn handshake_traffic_secrets_and_keys() {
    let hs = handshake();
    let hello_hash = hex_array(HELLO_HASH);
    let client = hs.client_handshake_traffic_secret(&hello_hash);
    let server = hs.server_handshake_traffic_secret(&hello_hash);
    assert_eq!(client.as_bytes(), hex(CLIENT_HS_TRAFFIC));
    assert_eq!(server.as_bytes(), hex(SERVER_HS_TRAFFIC));

    for (secret, key, iv) in [
        (&client, CLIENT_HS_KEY, CLIENT_HS_IV),
        (&server, SERVER_HS_KEY, SERVER_HS_IV),
    ] {
        let tk = secret.traffic_key(Suite::AES_128_GCM_SHA256);
        assert_eq!(tk.algorithm(), AeadAlgorithm::Aes128Gcm);
        assert_eq!(tk.key(), hex(key));
        assert_eq!(tk.iv(), &hex_array(iv));
    }
}

#[test]
fn application_traffic_and_master_derived_secrets() {
    let ms = master();
    let fin_hash = hex_array(SERVER_FINISHED_HASH);
    let client = ms.client_application_traffic_secret(&fin_hash);
    let server = ms.server_application_traffic_secret(&fin_hash);
    assert_eq!(client.as_bytes(), hex(CLIENT_AP_TRAFFIC));
    assert_eq!(server.as_bytes(), hex(SERVER_AP_TRAFFIC));
    assert_eq!(
        ms.exporter_master_secret(&fin_hash).as_bytes(),
        hex(EXPORTER_MASTER_SECRET)
    );
    let res = ms.resumption_master_secret(&hex_array(CLIENT_FINISHED_HASH));
    assert_eq!(res.as_bytes(), hex(RESUMPTION_MASTER_SECRET));

    for (secret, key, iv) in [
        (&client, CLIENT_AP_KEY, CLIENT_AP_IV),
        (&server, SERVER_AP_KEY, SERVER_AP_IV),
    ] {
        let tk = secret.traffic_key(Suite::AES_128_GCM_SHA256);
        assert_eq!(tk.key(), hex(key));
        assert_eq!(tk.iv(), &hex_array(iv));
    }
}

#[test]
fn finished_keys_and_verify_data() {
    let hs = handshake();
    let hello_hash = hex_array(HELLO_HASH);

    let server = hs
        .server_handshake_traffic_secret(&hello_hash)
        .finished_key();
    assert_eq!(server.as_bytes(), hex(SERVER_FINISHED_KEY));
    // the server's flight up to CertificateVerify, without its Finished
    let flight = hex(SERVER_HS_PAYLOAD);
    let cv_hash = Sha256::new()
        .chain(&hex(CLIENT_HELLO_PAYLOAD))
        .chain(&hex(SERVER_HELLO_PAYLOAD))
        .chain(&flight[..flight.len() - FINISHED_MSG_LEN])
        .finish();
    assert_eq!(server.verify_data(&cv_hash), hex_array(SERVER_VERIFY_DATA));
    assert_eq!(server.verify(&cv_hash, &hex(SERVER_VERIFY_DATA)), Ok(()));

    let client = hs
        .client_handshake_traffic_secret(&hello_hash)
        .finished_key();
    assert_eq!(client.as_bytes(), hex(CLIENT_FINISHED_KEY));
    let fin_hash = hex_array(SERVER_FINISHED_HASH);
    assert_eq!(client.verify_data(&fin_hash), hex_array(CLIENT_VERIFY_DATA));
    // the verify_data is the body of the trace's client Finished message
    assert_eq!(hex(CLIENT_FINISHED_PAYLOAD)[4..], hex(CLIENT_VERIFY_DATA));
}

#[test]
fn a_wrong_verify_data_is_refused() {
    let key = handshake()
        .server_handshake_traffic_secret(&hex_array(HELLO_HASH))
        .finished_key();
    let hash = transcript(&[CLIENT_HELLO_PAYLOAD]);
    let good = key.verify_data(&hash);
    for i in 0..good.len() * 8 {
        let mut bad = good;
        bad[i / 8] ^= 1 << (i % 8);
        assert_eq!(key.verify(&hash, &bad), Err(Error::BadFinished), "bit {i}");
    }
    for len in [0, 31, 33] {
        let mut odd = good.to_vec();
        odd.resize(len, 0);
        assert_eq!(key.verify(&hash, &odd), Err(Error::DecodeError), "{len}");
    }
    assert_eq!(key.verify(&hash, &good), Ok(()));
    assert_eq!(
        Error::BadFinished.alert(),
        Some(torajs_tls::AlertDescription::DecryptError)
    );
}

#[test]
fn derived_keys_open_the_trace_records() {
    let hs = handshake();
    let server = hs.server_handshake_traffic_secret(&hex_array(HELLO_HASH));
    let mut rx = server
        .traffic_key(Suite::AES_128_GCM_SHA256)
        .record_cipher(CpuFeatures::compile_time());
    let mut rec = hex(SERVER_HS_RECORD);
    let opened = rx.open(&mut rec).unwrap();
    assert_eq!(opened.content_type(), ContentType::Handshake);
    assert_eq!(rec[opened.range()], hex(SERVER_HS_PAYLOAD));

    let client = master().client_application_traffic_secret(&hex_array(SERVER_FINISHED_HASH));
    let mut rx = client
        .traffic_key(Suite::AES_128_GCM_SHA256)
        .record_cipher(CpuFeatures::portable());
    let mut rec = hex(CLIENT_APPDATA_RECORD);
    let opened = rx.open(&mut rec).unwrap();
    assert_eq!(rec[opened.range()], hex(CLIENT_APPDATA_PAYLOAD));
}

/// The next generations of the trace's client application secret
/// (§7.2), and the key and IV of the first; RFC 8448 has no `KeyUpdate`,
/// so these come from an independent HKDF implementation.
#[test]
fn key_update_generations() {
    let c0 = master().client_application_traffic_secret(&hex_array(SERVER_FINISHED_HASH));
    let c1 = c0.next();
    assert_eq!(
        c1.as_bytes(),
        hex("fcdfcc72725aaee48bf64e4fd8b749cdbdbab39d90da0b26e2245ca6ea167207")
    );
    let tk = c1.traffic_key(Suite::AES_128_GCM_SHA256);
    assert_eq!(tk.key(), hex("3879d82f5f14056e623f2ce5bfc66fce"));
    assert_eq!(tk.iv(), &hex_array("5dfb2c5938c3379b6cc5d1f2"));
    let c1_bytes = c1.as_bytes().to_vec();
    assert_ne!(c1.next().as_bytes(), c1_bytes);
}

/// A whole SHA-384 schedule with fixed inputs (shared secret 0x01..0x30,
/// transcript hashes SHA-384 of "hs", "ap" and "res"), against values
/// computed with an independent HKDF implementation. The early secret is
/// the well-known SHA-384 value with no PSK.
#[test]
fn sha384_schedule() {
    let ecdhe: Vec<u8> = (1..=48).collect();
    let early = EarlySecret::<Sha384>::new();
    assert_eq!(
        early.as_bytes(),
        hex(
            "7ee8206f5570023e6dc7519eb1073bc4e791ad37b5c382aa10ba18e2357e7169\
             71f9362f2c2fe2a76bfd78dfec4ea9b5"
        )
    );
    let hs = early.into_handshake_secret(&ecdhe);
    assert_eq!(
        hs.as_bytes(),
        hex(
            "48c650affee3293e57591b978b45afe555814102deb1d35a9c1cc935f2090829\
             0454c4bccd820b33d1b499da6e7b6c90"
        )
    );
    let hs_hash = Sha384::digest(b"hs");
    let c_hs = hs.client_handshake_traffic_secret(&hs_hash);
    let s_hs = hs.server_handshake_traffic_secret(&hs_hash);
    check384(
        &c_hs,
        "02185ca0432ee159615c0cdd28507ab3016a8477c89eeb4a76bcd821f8c3e895\
         dda454469c8b48300dc9ad6e02d3eb7f",
        "2797227e5dcb04a1e47f6b93cbf89f507ea141909ff273c2c2d6ee2b6ec748cd",
        "73da5c3adb80c8b19063fe84",
        "2142789acf853926d4e35c7396a3f4e4968c9e62c5a23224e5b4ffcebe90ea9e\
         7e6c98dbed74971dbd8b5ca9b0da0dce",
    );
    check384(
        &s_hs,
        "b36a7b78cf4db99f13baec5c196e38a55180f0261a690a26508bb34ec2f50626\
         3fb23d9cb113cfd9686ecfef95273e82",
        "6d77fee168813c931b566399201b32862ea14612690aa3b74c6508906ae2e39a",
        "b2d1b0efb56405571d5f47d8",
        "422f4bcae04bd4c35a7a53180f058575f7457a0e507eaef1b672bd67b40ece1e\
         b4cd659c7ad22d1bb52e029dde6e65e6",
    );

    let ms = hs.into_master_secret();
    assert_eq!(
        ms.as_bytes(),
        hex(
            "9c4bcb67268f8b38a02d462087c52f05a452e3ece93fd0806bb61302fa7892af\
             8c5cbaee18685854327f78cb6fd2e276"
        )
    );
    let ap_hash = Sha384::digest(b"ap");
    assert_eq!(
        s_hs.finished_key().verify_data(&ap_hash).as_slice(),
        hex(
            "ef8ea0e06d0248d1bb49b60653573e7f1ecf350af468a9c74e5b8beebe8f7d40\
             319c24b3635c3fcacfe8d4c9113a923a"
        )
    );
    let c_ap = ms.client_application_traffic_secret(&ap_hash);
    check384(
        &c_ap,
        "c2057ad0b395d38b525a505c1072fb66b74920889319c701edea2c6843eb9174\
         c51a6e8fed9537c40608db7382983a1c",
        "d707f7f11c4ad08c2cb0b0fd7b876f7207600d901ed637a3756cfe4adfae5a90",
        "aacb144035a89c19d6d26243",
        "427bf27aae2cd47ce3d70a0201bf987fea3e35a99c7ccd92655d4306efc539d1\
         a55a5afdb99253d9a7eba4946a711569",
    );
    check384(
        &ms.server_application_traffic_secret(&ap_hash),
        "05c0ea30e211443d74d4037fb8fb013e9cef98027a4dc4f9e45941f4e5876c7c\
         70fd84861db215341cacbefb25369736",
        "52f548a8e41afed311eecbdc3d16673d18d0bd56e2b8989323f5debc65362d76",
        "ab5a0f39937e912d6e6f38b5",
        "23142e96f45b7dd1dccf5c5a2ee43a49485f4b5f223a9d8adda95826feefef7b\
         30e42b59cf1364555a05d9a80082adea",
    );
    assert_eq!(
        ms.exporter_master_secret(&ap_hash).as_bytes(),
        hex(
            "bd9485573bc49299bd377f8a3400dcb44ac9adc5bd2c64707775fdd6ff92a82c\
             75bedcf2aebd816395cbb943029f20ae"
        )
    );
    assert_eq!(
        ms.resumption_master_secret(&Sha384::digest(b"res"))
            .as_bytes(),
        hex(
            "c14e69679f07b3a852a2ff69c3222b8e12e1b73f028efb32193e038ca63d9bf7\
             cb5c55474df09b19ab6724b47176a293"
        )
    );
    let c_ap_1 = c_ap.next();
    assert_eq!(
        c_ap_1.as_bytes(),
        hex(
            "ef7125ea8527dbd1f6c2b4096ab1ba1c1777bdcee12759db0fe46d701a1224dd\
             d73b0d76f2c85e37db58f3039313b446"
        )
    );
    assert_eq!(
        c_ap_1.next().as_bytes(),
        hex(
            "c51182ede7d052cc022cacaa7f25f9491ecfdbad5b84012a835084987b488dc6\
             01b93a58cc9c6acad48f2bb0eeb45aa3"
        )
    );
}

/// What both kinds of SHA-384 traffic secret give, for one checker.
trait Traffic384 {
    fn bytes(&self) -> &[u8];
    fn key(&self) -> TrafficKey;
    fn finished(&self) -> FinishedKey<Sha384>;
}

macro_rules! traffic384 {
    ($($ty:ident),*) => {$(
        impl Traffic384 for $ty<Sha384> {
            fn bytes(&self) -> &[u8] {
                self.as_bytes()
            }

            fn key(&self) -> TrafficKey {
                self.traffic_key(Suite::AES_256_GCM_SHA384)
            }

            fn finished(&self) -> FinishedKey<Sha384> {
                self.finished_key()
            }
        }
    )*};
}

traffic384!(HandshakeTrafficSecret, ApplicationTrafficSecret);

fn check384(secret: &impl Traffic384, bytes: &str, key: &str, iv: &str, finished: &str) {
    assert_eq!(secret.bytes(), hex(bytes));
    let tk = secret.key();
    assert_eq!(tk.key(), hex(key));
    assert_eq!(tk.iv(), &hex_array(iv));
    assert_eq!(secret.finished().as_bytes(), hex(finished));
}

#[test]
fn key_lengths_follow_the_aead() {
    let s = handshake().client_handshake_traffic_secret(&hex_array(HELLO_HASH));
    for (suite, aead, len) in [
        (Suite::AES_128_GCM_SHA256, AeadAlgorithm::Aes128Gcm, 16),
        (
            Suite::CHACHA20_POLY1305_SHA256,
            AeadAlgorithm::ChaCha20Poly1305,
            32,
        ),
    ] {
        let tk = s.traffic_key(suite);
        assert_eq!((tk.algorithm(), tk.key().len()), (aead, len));
        assert_eq!((suite.aead(), aead.key_len()), (aead, len));
        // the IV does not depend on the AEAD; the key's length is part of
        // its HkdfLabel, so only the AES-128 key is the trace's
        assert_eq!(tk.iv(), &hex_array(CLIENT_HS_IV));
        assert_eq!(tk.key() == hex(CLIENT_HS_KEY), len == 16);
        // a key of each kind seals and opens a record
        let cpu = CpuFeatures::portable();
        let (mut tx, mut rx) = (tk.record_cipher(cpu), tk.record_cipher(cpu));
        let mut buf = [0u8; 64];
        buf[5..8].copy_from_slice(b"abc");
        let n = tx
            .seal(ContentType::ApplicationData, &mut buf, 3, 0)
            .unwrap();
        let opened = rx.open(&mut buf[..n]).unwrap();
        assert_eq!(buf[opened.range()], *b"abc");
    }
}

#[test]
fn suites_pair_each_aead_with_its_hash() {
    let all = [
        (
            CipherSuite::Aes128GcmSha256,
            0x1301,
            AeadAlgorithm::Aes128Gcm,
            32,
        ),
        (
            CipherSuite::Aes256GcmSha384,
            0x1302,
            AeadAlgorithm::Aes256Gcm,
            48,
        ),
        (
            CipherSuite::ChaCha20Poly1305Sha256,
            0x1303,
            AeadAlgorithm::ChaCha20Poly1305,
            32,
        ),
    ];
    for (suite, code, aead, hash_len) in all {
        assert_eq!((suite.code(), u16::from(suite)), (code, code));
        assert_eq!(CipherSuite::from_code(code), Some(suite));
        assert_eq!((suite.aead(), suite.hash_len()), (aead, hash_len));
        let s256 = Suite::<Sha256>::from_cipher_suite(suite);
        let s384 = Suite::<Sha384>::from_cipher_suite(suite);
        assert_eq!(
            (s256.is_some(), s384.is_some()),
            (hash_len == 32, hash_len == 48)
        );
        if let Some(s) = s256 {
            assert_eq!(CipherSuite::from(s), suite);
        }
        if let Some(s) = s384 {
            assert_eq!(s.cipher_suite(), suite);
        }
    }
    for code in [0x0000, 0x1300, 0x1304, 0x1305, 0x130a, 0xc02f] {
        assert_eq!(CipherSuite::from_code(code), None);
    }
    assert_eq!(
        CipherSuite::DEFAULT
            .iter()
            .map(|s| s.code())
            .collect::<Vec<_>>(),
        [0x1301, 0x1303, 0x1302]
    );
    assert_eq!(
        Suite::AES_128_GCM_SHA256.cipher_suite(),
        CipherSuite::Aes128GcmSha256
    );
    assert_eq!(Suite::AES_256_GCM_SHA384.aead(), AeadAlgorithm::Aes256Gcm);
    assert_eq!(
        format!("{:?}", Suite::CHACHA20_POLY1305_SHA256),
        "Suite(ChaCha20Poly1305Sha256)"
    );
    assert_eq!(
        CipherSuite::Aes256GcmSha384.to_string(),
        "TLS_AES_256_GCM_SHA384"
    );
}

#[test]
fn debug_output_names_types_only() {
    let hs = handshake();
    let hello_hash = hex_array(HELLO_HASH);
    let traffic = hs.client_handshake_traffic_secret(&hello_hash);
    let key = traffic.traffic_key(Suite::CHACHA20_POLY1305_SHA256);
    let printed = [
        format!("{:?}", EarlySecret::<Sha256>::new()),
        format!("{hs:?}"),
        format!("{traffic:?}"),
        format!("{:?}", traffic.finished_key()),
        format!("{key:?}"),
    ];
    assert_eq!(
        printed,
        [
            "EarlySecret { .. }",
            "HandshakeSecret { .. }",
            "HandshakeTrafficSecret { .. }",
            "FinishedKey { .. }",
            "TrafficKey { aead: ChaCha20Poly1305, .. }",
        ]
    );
}

#[test]
fn public_types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<EarlySecret<Sha256>>();
    check::<HandshakeSecret<Sha384>>();
    check::<MasterSecret<Sha256>>();
    check::<HandshakeTrafficSecret<Sha384>>();
    check::<ApplicationTrafficSecret<Sha256>>();
    check::<FinishedKey<Sha256>>();
    check::<TrafficKey>();
    check::<torajs_tls::key_schedule::Secret<Sha256>>();
    check::<AeadAlgorithm>();
    check::<CipherSuite>();
    check::<Suite<Sha384>>();
}

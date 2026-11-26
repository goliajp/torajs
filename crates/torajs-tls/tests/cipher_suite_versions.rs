//! TLS 1.2 suites never pass for TLS 1.3 ones, in a build with or without
//! the `tls12` feature.

mod common;

use common::{join_typed, split};
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_tls::client::{ClientConfig, ServerHelloMessage};
use torajs_tls::key_schedule::Suite;
use torajs_tls::{CipherSuite, Error, ProtocolVersion};

const HRR_RANDOM: [u8; 32] = [
    0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8, 0x91,
    0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8, 0x33, 0x9c,
];

/// A TLS 1.3 `ServerHello`, or a `HelloRetryRequest`, choosing `suite`.
fn hello(suite: u16, retry: bool) -> Vec<u8> {
    let mut head = vec![0x03, 0x03];
    head.extend_from_slice(if retry { &HRR_RANDOM } else { &[0x5a; 32] });
    head.push(0);
    head.extend_from_slice(&suite.to_be_bytes());
    head.push(0);
    let share = if retry {
        vec![0x00, 0x17]
    } else {
        let mut s = vec![0x00, 0x1d, 0x00, 0x20];
        s.extend_from_slice(&[9; 32]);
        s
    };
    let message = join_typed(2, &head, &[(43, vec![3, 4]), (51, share)]);
    assert_eq!(split(&message).1.len(), 2);
    message
}

#[test]
fn a_tls_1_3_hello_naming_a_tls_1_2_suite_is_an_illegal_parameter() {
    assert!(ServerHelloMessage::parse(&hello(0x1301, false)).is_ok());
    assert!(ServerHelloMessage::parse(&hello(0x1301, true)).is_ok());
    for suite in [0xc02b, 0xc02f, 0xcca9, 0xcca8, 0xc02c, 0xc030] {
        for retry in [false, true] {
            assert_eq!(
                ServerHelloMessage::parse(&hello(suite, retry)),
                Err(Error::IllegalParameter),
                "{suite:#06x} {retry}"
            );
        }
    }
}

#[test]
fn tls_1_3_suites_report_their_version() {
    for &suite in CipherSuite::DEFAULT {
        assert_eq!(suite.version(), ProtocolVersion::Tls13);
    }
    assert!(Suite::<Sha256>::from_cipher_suite(CipherSuite::Aes128GcmSha256).is_some());
    assert!(Suite::<Sha384>::from_cipher_suite(CipherSuite::Aes256GcmSha384).is_some());
    assert_eq!(
        ProtocolVersion::try_from(0x0304),
        Ok(ProtocolVersion::Tls13)
    );
    assert_eq!(u16::from(ProtocolVersion::Tls12), 0x0303);
    assert_eq!(ProtocolVersion::Tls13.to_string(), "TLS 1.3");
    assert_eq!(
        ProtocolVersion::try_from(0x0301),
        Err(Error::IllegalParameter)
    );
}

#[cfg(feature = "tls12")]
#[test]
fn tls_1_2_suites_have_their_code_points_hashes_and_names() {
    let table = [
        (0xc02b, "TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256", 32),
        (0xc02f, "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256", 32),
        (0xcca9, "TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256", 32),
        (0xcca8, "TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256", 32),
        (0xc02c, "TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384", 48),
        (0xc030, "TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384", 48),
    ];
    assert_eq!(CipherSuite::DEFAULT_TLS12.len(), table.len());
    for (&suite, (code, name, hash_len)) in CipherSuite::DEFAULT_TLS12.iter().zip(table) {
        assert_eq!(suite.code(), code);
        assert_eq!(CipherSuite::from_code(code), Some(suite));
        assert_eq!(suite.to_string(), name);
        assert_eq!(suite.hash_len(), hash_len);
        assert_eq!(suite.version(), ProtocolVersion::Tls12);
        // a TLS 1.2 suite shares a hash with a TLS 1.3 one, not the key schedule
        assert!(Suite::<Sha256>::from_cipher_suite(suite).is_none());
        assert!(Suite::<Sha384>::from_cipher_suite(suite).is_none());
    }
}

#[cfg(feature = "tls12")]
#[test]
fn a_tls_1_3_suite_list_refuses_tls_1_2_suites() {
    let mixed = [
        CipherSuite::Aes128GcmSha256,
        CipherSuite::EcdheRsaAes128GcmSha256,
    ];
    assert_eq!(
        ClientConfig::new().with_cipher_suites(&mixed).err(),
        Some(Error::InvalidConfig)
    );
}

#[cfg(not(feature = "tls12"))]
#[test]
fn without_the_feature_tls_1_2_code_points_are_unknown() {
    for code in [0xc02b, 0xc02f, 0xcca9, 0xcca8, 0xc02c, 0xc030] {
        assert_eq!(CipherSuite::from_code(code), None);
    }
    assert!(
        ClientConfig::new()
            .with_cipher_suites(CipherSuite::DEFAULT)
            .is_ok()
    );
}

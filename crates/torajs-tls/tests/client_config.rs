//! The checks on the client configuration and on server names.

use torajs_tls::client::{ClientConfig, DnsName};
use torajs_tls::{CipherSuite, Error, NamedGroup, SignatureScheme};

#[test]
fn empty_or_repeated_lists_are_refused() {
    let c = ClientConfig::new();
    assert_eq!(c.with_cipher_suites(&[]), Err(Error::InvalidConfig));
    assert_eq!(
        c.with_cipher_suites(&[CipherSuite::Aes128GcmSha256, CipherSuite::Aes128GcmSha256]),
        Err(Error::InvalidConfig)
    );
    assert_eq!(c.with_signature_schemes(&[]), Err(Error::InvalidConfig));
    assert_eq!(
        c.with_signature_schemes(&[
            SignatureScheme::RsaPkcs1Sha256,
            SignatureScheme::EcdsaSecp256r1Sha256,
            SignatureScheme::RsaPkcs1Sha256,
        ]),
        Err(Error::InvalidConfig)
    );
    assert_eq!(c.with_groups(&[]), Err(Error::InvalidConfig));
    assert_eq!(
        c.with_groups(&[NamedGroup::X25519, NamedGroup::X25519]),
        Err(Error::InvalidConfig)
    );
    assert_eq!(c.groups(), NamedGroup::DEFAULT);
}

#[test]
fn server_names() {
    let label63 = "a".repeat(63);
    let name253 = [&label63[..], &label63, &label63, &"b".repeat(61)].join(".");
    assert_eq!(name253.len(), 253);
    let good = [
        "server",
        "example.com",
        "a-b.example",
        "xn--bcher-kva.example",
        "_acme.example",
        "EXAMPLE.com",
        "1example.com",
        "example.c0m",
        &label63,
        &name253,
    ];
    for name in good {
        assert_eq!(DnsName::new(name).map(|n| n.as_str()), Ok(name), "{name}");
    }
    assert_eq!(
        DnsName::new("example.com.").unwrap().as_str(),
        "example.com"
    );
    let label64 = "a".repeat(64);
    let name254 = format!("{name253}x");
    let bad = [
        "",
        ".",
        "..",
        "example.com..",
        ".example.com",
        "a..b",
        "-a.example",
        "a-.example",
        "a b.example",
        "exämple.com",
        "a*.example",
        "a/b",
        &label64,
        &name254,
        "192.0.2.1",
        "192.0.2.1.",
        "example.123",
        "::1",
        "[::1]",
        "2001:db8::1",
    ];
    for name in bad {
        assert_eq!(DnsName::new(name), Err(Error::InvalidServerName), "{name}");
    }
    let n = DnsName::new("example.com").unwrap();
    assert_eq!(n.to_string(), "example.com");
    assert_eq!(format!("{n:?}"), "DnsName(\"example.com\")");
}

#[test]
fn names_compare_without_ascii_case() {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    fn hash(n: DnsName<'_>) -> u64 {
        let mut h = DefaultHasher::new();
        n.hash(&mut h);
        h.finish()
    }
    let lower = DnsName::new("example.com").unwrap();
    let mixed = DnsName::try_from("ExAmple.COM.").unwrap();
    assert_eq!(lower, mixed);
    assert_eq!(hash(lower), hash(mixed));
    assert_eq!(mixed.as_str(), "ExAmple.COM");
    assert_ne!(lower, DnsName::new("example.co").unwrap());
    assert_ne!(lower, DnsName::new("example.org").unwrap());
    assert_eq!(DnsName::try_from("::1"), Err(Error::InvalidServerName));
    let a = ClientConfig::new().with_server_name(lower);
    assert_eq!(a, ClientConfig::new().with_server_name(mixed));
}

#[test]
fn defaults_and_code_points() {
    let c = ClientConfig::default();
    assert_eq!(c, ClientConfig::new());
    assert_eq!(c.server_name(), None);
    assert!(c.alpn().is_empty());
    assert_eq!(c.cipher_suites(), CipherSuite::DEFAULT);
    assert_eq!(c.signature_schemes(), SignatureScheme::DEFAULT);
    assert!(c.middlebox_compatibility());
    assert_eq!(c.min_rsa_bits(), 1024);
    // below what can be verified, the floor stays at 1024
    for (bits, floor) in [(0, 1024), (768, 1024), (1024, 1024), (3072, 3072)] {
        assert_eq!(c.with_min_rsa_bits(bits).min_rsa_bits(), floor);
    }
    for s in SignatureScheme::DEFAULT {
        assert_eq!(SignatureScheme::from_code(s.code()), Some(*s));
        assert_eq!(u16::from(*s), s.code());
    }
    for g in NamedGroup::DEFAULT {
        assert_eq!(NamedGroup::from_code(g.code()), Some(*g));
    }
    assert_eq!(NamedGroup::X25519.to_string(), "x25519");
    assert_eq!(
        SignatureScheme::RsaPkcs1Sha512.to_string(),
        "rsa_pkcs1_sha512"
    );
}

#[test]
fn code_points_convert_with_try_from() {
    for s in SignatureScheme::DEFAULT {
        assert_eq!(SignatureScheme::try_from(s.code()), Ok(*s));
    }
    for g in NamedGroup::DEFAULT {
        assert_eq!(NamedGroup::try_from(g.code()), Ok(*g));
    }
    for c in CipherSuite::DEFAULT {
        assert_eq!(CipherSuite::try_from(c.code()), Ok(*c));
    }
    // ecdsa_sha1, secp521r1, TLS_AES_128_CCM_SHA256
    assert_eq!(
        SignatureScheme::try_from(0x0203),
        Err(Error::IllegalParameter)
    );
    assert_eq!(NamedGroup::try_from(0x0019), Err(Error::IllegalParameter));
    assert_eq!(CipherSuite::try_from(0x1304), Err(Error::IllegalParameter));
}

#[test]
fn certificate_error_has_its_source() {
    use core::error::Error as _;

    let inner = torajs_tls::torajs_x509::Error::UnknownIssuer;
    let outer = Error::Certificate(inner);
    let source = outer.source().map(|e| e.to_string());
    assert_eq!(source, Some(inner.to_string()));
    assert!(Error::DecodeError.source().is_none());
}

//! Server name syntax and host-name matching against the subject
//! alternative name (RFC 9525 §6, RFC 6125 §6.4).

mod names;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use names::{cert, dns, ip, san};
use torajs_x509::{Cert, DnsName, Error, ServerName};

fn check(entries: &[Vec<u8>], reference: &str) -> Result<(), Error> {
    let der = cert(None, Some(&san(entries)));
    let name = ServerName::try_from(reference).unwrap();
    Cert::parse(&der).unwrap().verify_is_valid_for_name(&name)
}

#[test]
fn dns_name_syntax() {
    let label63 = "a".repeat(63);
    let label64 = "a".repeat(64);
    // 4 labels of 63 and one of 1, with dots: 4 * 64 + 1 = 257; trim to 253
    let long253 = format!("{0}.{0}.{0}.{1}", label63, "a".repeat(61));
    let long254 = format!("{0}.{0}.{0}.{1}", label63, "a".repeat(62));
    assert_eq!(long253.len(), 253);
    let absolute253 = format!("{long253}.");
    let cases: &[(&str, bool)] = &[
        ("example.com", true),
        ("EXAMPLE.com", true),
        ("example.com.", true),
        ("localhost", true),
        ("a-b.c-d.example", true),
        ("_srv._tcp.example.com", true),
        ("xn--bcher-kva.example", true),
        ("123.example", true),
        ("example.123a", true),
        (&format!("{label63}.com"), true),
        (&long253, true),
        (&absolute253, true),
        ("", false),
        (".", false),
        ("example..com", false),
        (".example.com", false),
        ("example.com..", false),
        ("-example.com", false),
        ("example-.com", false),
        ("exa mple.com", false),
        ("*.example.com", false),
        ("*", false),
        ("w*.example.com", false),
        ("bücher.example", false),
        ("192.0.2.1", false),
        ("example.123", false),
        ("1", false),
        (&format!("{label64}.com"), false),
        (&long254, false),
    ];
    for &(name, ok) in cases {
        assert_eq!(DnsName::try_from(name).is_ok(), ok, "{name:?}");
    }
}

#[test]
fn dns_name_equality_ignores_case_and_root() {
    let hash = |n: &DnsName<'_>| {
        let mut h = DefaultHasher::new();
        n.hash(&mut h);
        h.finish()
    };
    let a = DnsName::try_from("WWW.Example.com.").unwrap();
    let b = DnsName::try_from("www.example.COM").unwrap();
    assert_eq!(a, b);
    assert_eq!(hash(&a), hash(&b));
    assert_ne!(a, DnsName::try_from("www.example.org").unwrap());
    assert_eq!(a.as_str(), "WWW.Example.com.");
    assert_eq!(a.to_string(), "WWW.Example.com.");
}

#[test]
fn server_name_parsing() {
    let v4 = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
    assert_eq!(
        ServerName::try_from("192.0.2.1"),
        Ok(ServerName::IpAddress(v4))
    );
    let v6: Ipv6Addr = "2001:db8::1".parse().unwrap();
    assert_eq!(
        ServerName::try_from("2001:db8::1"),
        Ok(ServerName::IpAddress(IpAddr::V6(v6)))
    );
    assert!(matches!(
        ServerName::try_from("example.com"),
        Ok(ServerName::DnsName(_))
    ));
    // leading zeros are not an IPv4 literal, and an all-digit last label
    // is not a DNS name
    assert_eq!(ServerName::try_from("01.2.3.4"), Err(Error::InvalidDnsName));
    assert_eq!(ServerName::try_from("[::1]"), Err(Error::InvalidDnsName));
    assert_eq!(ServerName::try_from(""), Err(Error::InvalidDnsName));
    assert_eq!(ServerName::from(v4).to_string(), "192.0.2.1");
}

// (presented dNSName, reference name, matches)
const DNS_MATCHES: &[(&str, &str, bool)] = &[
    ("example.com", "example.com", true),
    ("Example.COM", "example.com", true),
    ("example.com", "EXAMPLE.com", true),
    // a trailing dot on the reference is ignored; a presented name may not
    // be absolute
    ("example.com", "example.com.", true),
    ("example.com.", "example.com", false),
    ("example.com.", "example.com.", false),
    ("example.com", "www.example.com", false),
    ("www.example.com", "example.com", false),
    ("example.com", "example.co", false),
    ("example.co", "example.com", false),
    // the wildcard is a whole leftmost label standing for exactly one label
    ("*.example.com", "www.example.com", true),
    ("*.example.com", "WWW.Example.COM.", true),
    ("*.Example.com", "www.example.com", true),
    ("*.example.com", "example.com", false),
    ("*.example.com", "a.b.example.com", false),
    ("*.example.com", "wwwexample.com", false),
    ("*.co.uk", "example.co.uk", true),
    ("*.com", "example.com", false),
    ("*.", "example", false),
    ("*", "example", false),
    ("w*.example.com", "www.example.com", false),
    ("*w.example.com", "www.example.com", false),
    ("w*w.example.com", "www.example.com", false),
    ("www.*.example.com", "www.a.example.com", false),
    ("*.*.example.com", "a.b.example.com", false),
    ("**.example.com", "www.example.com", false),
    // internationalized names compare as A-labels, octet for octet
    ("xn--bcher-kva.example", "xn--bcher-kva.example", true),
    ("XN--BCHER-KVA.example", "xn--bcher-kva.example", true),
    ("*.example.com", "xn--bcher-kva.example.com", true),
    ("bücher.example", "xn--bcher-kva.example", false),
    ("xn--bcher-kva.example", "xn--bcher-kvb.example", false),
    // malformed presented names never match
    ("exa mple.com", "example.com", false),
    ("example..com", "example.com", false),
    (".example.com", "example.com", false),
    ("-a.example.com", "a.example.com", false),
    ("_srv.example.com", "_srv.example.com", true),
];

#[test]
fn dns_matching_table() {
    for &(presented, reference, expected) in DNS_MATCHES {
        let got = check(&[dns(presented)], reference);
        let want = if expected {
            Ok(())
        } else {
            Err(Error::CertNotValidForName)
        };
        assert_eq!(got, want, "{presented:?} against {reference:?}");
    }
}

#[test]
fn a_null_byte_in_a_presented_name_never_matches() {
    let mut entry = b"example.com".to_vec();
    entry.push(0);
    let der = cert(None, Some(&san(&[names::tlv(0x82, &entry)])));
    let name = ServerName::try_from("example.com").unwrap();
    assert_eq!(
        Cert::parse(&der).unwrap().verify_is_valid_for_name(&name),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn any_entry_may_match() {
    let entries = [
        dns("a.example.com"),
        ip(&[192, 0, 2, 1]),
        names::tlv(0x81, b"user@example.com"),
        dns("b.example.com"),
    ];
    assert_eq!(check(&entries, "b.example.com"), Ok(()));
    assert_eq!(check(&entries, "a.example.com"), Ok(()));
    assert_eq!(check(&entries, "192.0.2.1"), Ok(()));
    assert_eq!(
        check(&entries, "c.example.com"),
        Err(Error::CertNotValidForName)
    );
    // an rfc822Name or URI entry is not a DNS name
    assert_eq!(
        check(&[names::tlv(0x86, b"example.com")], "example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn ip_matching() {
    let v4 = [192, 0, 2, 1];
    let mapped = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 192, 0, 2, 1];
    let v6: [u8; 16] = "2001:db8::1".parse::<Ipv6Addr>().unwrap().octets();
    let cases: &[(&[u8], &str, bool)] = &[
        (&v4, "192.0.2.1", true),
        (&v4, "192.0.2.2", false),
        // IPv4 and its IPv4-mapped IPv6 form do not match each other
        (&v4, "::ffff:192.0.2.1", false),
        (&mapped, "192.0.2.1", false),
        (&mapped, "::ffff:192.0.2.1", true),
        (&v6, "2001:db8::1", true),
        (&v6, "2001:DB8:0:0:0:0:0:1", true),
        (&v6, "2001:db8::2", false),
    ];
    for &(presented, reference, expected) in cases {
        let got = check(&[ip(presented)], reference);
        let want = if expected {
            Ok(())
        } else {
            Err(Error::CertNotValidForName)
        };
        assert_eq!(got, want, "{presented:?} against {reference:?}");
    }
    // an address never matches a dNSName spelling it, nor the reverse
    assert_eq!(
        check(&[dns("192.0.2.1")], "192.0.2.1"),
        Err(Error::CertNotValidForName)
    );
    assert_eq!(
        check(&[ip(&[127, 0, 0, 1])], "localhost"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn malformed_or_missing_subject_alt_name() {
    let name = ServerName::try_from("example.com").unwrap();
    let verify = |der: Vec<u8>| Cert::parse(&der).unwrap().verify_is_valid_for_name(&name);
    // no extension: the common name is never consulted
    assert_eq!(verify(cert(None, None)), Err(Error::CertNotValidForName));
    // an empty GeneralNames
    assert_eq!(verify(cert(None, Some(&san(&[])))), Err(Error::BadDer));
    // an iPAddress entry of the wrong length
    assert_eq!(
        verify(cert(None, Some(&san(&[ip(&[1, 2, 3, 4, 5])])))),
        Err(Error::BadDer)
    );
    // a universal tag is not a GeneralName
    assert_eq!(
        verify(cert(None, Some(&san(&[names::tlv(0x16, b"example.com")])))),
        Err(Error::BadDer)
    );
    // context-specific identifiers outside the nine GeneralName forms:
    // [2] constructed, [4] primitive and [9]
    for id in [0xa2, 0x84, 0x89] {
        assert_eq!(
            verify(cert(None, Some(&san(&[names::tlv(id, b"example.com")])))),
            Err(Error::BadDer),
            "{id:#04x}"
        );
    }
    // bytes after the sequence
    let mut trailing = san(&[dns("example.com")]);
    trailing.push(0);
    assert_eq!(
        verify(cert(None, Some(&trailing))),
        Err(Error::TrailingData)
    );
}

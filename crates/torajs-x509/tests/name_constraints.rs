//! DNS name constraints (RFC 5280 §4.2.1.10), and which names each type
//! of constraint applies to, over certificates assembled with chosen
//! subjects and subject alternative names.

mod names;

use names::{EMPTY_SUBJECT, OK, Outcome, VIOLATION, check, check_with, dns, ip, nc, tlv};
use torajs_x509::Error;

// (permitted dNSName bases, excluded dNSName bases, presented dNSName, result)
type DnsRow = (
    &'static [&'static str],
    &'static [&'static str],
    &'static str,
    Outcome,
);

const DNS_TABLE: &[DnsRow] = &[
    (&["example.com"], &[], "example.com", OK),
    (&["example.com"], &[], "EXAMPLE.Com", OK),
    (&["Example.COM"], &[], "www.example.com", OK),
    (&["example.com"], &[], "a.b.example.com", OK),
    (&["example.com"], &[], "badexample.com", VIOLATION),
    (&["example.com"], &[], "com", VIOLATION),
    (&["example.com"], &[], "example.org", VIOLATION),
    // a leading dot covers only the names below the base
    (&[".example.com"], &[], "example.com", VIOLATION),
    (&[".example.com"], &[], "www.example.com", OK),
    (&[".example.com"], &[], "wwwexample.com", VIOLATION),
    // the empty base covers every name
    (&[""], &[], "anything.example", OK),
    (&[], &[""], "anything.example", VIOLATION),
    // any one permitted base is enough
    (&["example.org", "example.com"], &[], "www.example.com", OK),
    (&[], &["example.com"], "www.example.com", VIOLATION),
    (&[], &["example.com"], "example.com", VIOLATION),
    (&[], &["example.com"], "example.org", OK),
    (&[], &[".example.com"], "example.com", OK),
    (&["example.com"], &["bad.example.com"], "ok.example.com", OK),
    (
        &["example.com"],
        &["bad.example.com"],
        "bad.example.com",
        VIOLATION,
    ),
    (
        &["example.com"],
        &["bad.example.com"],
        "x.bad.example.com",
        VIOLATION,
    ),
    (
        &["example.com"],
        &["bad.example.com"],
        "other.org",
        VIOLATION,
    ),
    // a wildcard is permitted only when every expansion is
    (&["example.com"], &[], "*.example.com", OK),
    (&[".example.com"], &[], "*.example.com", OK),
    (&["www.example.com"], &[], "*.example.com", VIOLATION),
    (&[".foo.example.com"], &[], "*.example.com", VIOLATION),
    (&["example.com"], &[], "*.a.example.com", OK),
    // and excluded when any expansion is (CVE-2025-61727)
    (&[], &["bad.example.com"], "*.example.com", VIOLATION),
    (&[], &["BAD.Example.com"], "*.example.com", VIOLATION),
    (&[], &["example.com"], "*.example.com", VIOLATION),
    (&[], &[".example.com"], "*.example.com", VIOLATION),
    (&[], &["a.b.example.com"], "*.example.com", OK),
    (&[], &[".b.example.com"], "*.example.com", OK),
    (&[], &["bad.example.org"], "*.example.com", OK),
    (&[], &["xbad.example.com"], "*.bad.example.com", OK),
    (
        &["example.com"],
        &["bad.example.com"],
        "*.example.com",
        VIOLATION,
    ),
    // a malformed presented name cannot be compared
    (
        &["example.com"],
        &[],
        "a..example.com",
        Err(Error::MalformedDnsIdentifier),
    ),
    (
        &[],
        &["example.com"],
        "*.com",
        Err(Error::MalformedDnsIdentifier),
    ),
    (
        &[],
        &["example.com"],
        "example.com.",
        Err(Error::MalformedDnsIdentifier),
    ),
];

#[test]
fn dns_constraints_table() {
    for (permitted, excluded, presented, want) in DNS_TABLE {
        let p: Vec<_> = permitted.iter().map(|b| dns(b)).collect();
        let e: Vec<_> = excluded.iter().map(|b| dns(b)).collect();
        let got = check(&nc(&p, &e), dns(presented));
        assert_eq!(&got, want, "{permitted:?} / {excluded:?} / {presented:?}");
    }
}

#[test]
fn constraints_apply_only_to_their_own_type() {
    let dns_only = nc(&[dns("example.com")], &[]);
    // an address, or a malformed DNS name, is not checked by DNS bases
    assert_eq!(check(&dns_only, ip(&[192, 0, 2, 1])), OK);
    assert_eq!(check(&dns_only, tlv(0x81, b"user@example.org")), OK);
    let ip_only = nc(&[ip(&[192, 0, 2, 0, 255, 255, 255, 0])], &[]);
    assert_eq!(check(&ip_only, dns("a..b")), OK);
    // a certificate with no names passes anything
    assert_eq!(check_with(&dns_only, EMPTY_SUBJECT, None), OK);
}

#[test]
fn other_types_fail_closed() {
    let rfc822 = |s: &str| tlv(0x81, s.as_bytes());
    let uri = |s: &str| tlv(0x86, s.as_bytes());
    // a name of the same type as a base fails, permitted or excluded
    assert_eq!(
        check(&nc(&[rfc822("example.com")], &[]), rfc822("a@example.com")),
        VIOLATION
    );
    assert_eq!(
        check(&nc(&[], &[uri("example.org")]), uri("https://example.com/")),
        VIOLATION
    );
    // a different type is not compared
    assert_eq!(
        check(
            &nc(&[rfc822("example.com")], &[]),
            uri("https://example.com/")
        ),
        OK
    );
    assert_eq!(
        check(&nc(&[rfc822("example.com")], &[]), dns("example.com")),
        OK
    );
}

#[test]
fn from_a_parsed_extension() {
    // the decoder takes the value as `Cert::name_constraints` holds it
    let value = nc(&[dns("example.com")], &[]);
    assert_eq!(check(&value, dns("www.example.com")), OK);
    assert_eq!(check(&value, dns("www.example.org")), VIOLATION);
}

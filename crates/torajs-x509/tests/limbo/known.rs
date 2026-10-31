//! Cases whose outcome differs from x509-limbo's expectation, each with the
//! reason. Every one is outside `bettertls`, so the subset run checks the
//! whole list. A case that starts to match its expectation, or that the
//! corpus no longer holds, fails the run until it is removed here.

use std::collections::BTreeMap;

const ANCHOR_FILTERED: &str = "a trust anchor contributes only its subject, key and name constraints; BoringSSL refuses this root, rustls/webpki accepts it, and loading trusted roots is where such roots are to be left out";
const ANCHOR: &str = "a trust anchor contributes only its subject, key and name constraints; BoringSSL and rustls/webpki accept it too";
const WEAK_RSA_ROOT: &str =
    "webpki requires RSA >= 2048 for signatures; this crate verifies 1024..=4096 as BoringSSL does";
const WEAK_RSA_LEAF: &str = "the end-entity key is not used by path validation; BoringSSL and rustls/webpki accept this weak RSA key, and a floor is the TLS policy's";
const LEAF_KEY: &str = "the end-entity key is not used by path validation; the crate cannot verify with it, so a handshake signed by it fails; BoringSSL and rustls/webpki accept the chain";
const AKI_SKI: &str = "authority / subject key identifiers are not required or compared, as in BoringSSL and rustls/webpki";
const SERIAL: &str =
    "serial numbers are kept as encoded, not checked, as in BoringSSL and rustls/webpki";
const CN: &str = "the subject common name is never read, so it is not checked against the SAN, as in BoringSSL and rustls/webpki";
const RSA_BITS: &str =
    "an RSA modulus need not be a multiple of 8 bits, as in BoringSSL and rustls/webpki";
const CABF_EKU: &str = "extended key usage is required only to list serverAuth when present, as in BoringSSL and rustls/webpki";
const PSL: &str =
    "wildcards are not checked against the public suffix list, as in BoringSSL and rustls/webpki";
const CRITICALITY: &str = "the criticality an issuer must give an extension (RFC 5280 / CA/B Forum profile) is not enforced, as in BoringSSL and rustls/webpki";
const PROFILE: &str = "certificate profile rule not enforced, as in BoringSSL and rustls/webpki";
const UNDERSCORE: &str = "'_' in a dNSName is accepted, as in Go, BoringSSL and rustls/webpki";
const LEADING_DOT: &str = "a dNSName constraint with a leading dot is accepted, covering the names below it, as in BoringSSL and rustls/webpki";
const CA_LEAF: &str = "only webpki refuses; BoringSSL, Go and OpenSSL accept";
const KEY_CERT_SIGN_LEAF: &str = "the end entity's key usage is not read by path validation; BoringSSL, Go and rustls/webpki accept it";
const DIRECTORY_NC: &str = "directoryName constraints are not compared and fail closed; BoringSSL accepts (a compatibility gap), rustls/webpki refuses";

pub fn deviations() -> BTreeMap<&'static str, &'static str> {
    [
        ("rfc5280::aki::critical-aki", ANCHOR_FILTERED),
        ("rfc5280::ski::critical-ski", ANCHOR_FILTERED),
        ("rfc5280::validity::expired-root", ANCHOR_FILTERED),
        ("rfc5280::unknown-critical-extension-root", ANCHOR_FILTERED),
        ("rfc5280::root-missing-basic-constraints", ANCHOR_FILTERED),
        ("rfc5280::root-inconsistent-ca-extensions", ANCHOR_FILTERED),
        ("rfc5280::root-non-critical-basic-constraints", ANCHOR),
        ("webpki::eku::root-has-eku", ANCHOR),
        ("webpki::forbidden-rsa-not-divisible-by-8-in-root", ANCHOR),
        ("webpki::forbidden-weak-rsa-key-in-root", WEAK_RSA_ROOT),
        ("webpki::forbidden-weak-rsa-in-leaf", WEAK_RSA_LEAF),
        ("webpki::forbidden-p192-leaf", LEAF_KEY),
        ("webpki::forbidden-dsa-leaf", LEAF_KEY),
        (
            "webpki::forbidden-rsa-key-not-divisible-by-8-in-leaf",
            RSA_BITS,
        ),
        ("rfc5280::aki::leaf-missing-aki", AKI_SKI),
        ("rfc5280::aki::intermediate-missing-aki", AKI_SKI),
        ("rfc5280::aki::cross-signed-root-missing-aki", AKI_SKI),
        ("rfc5280::ski::root-missing-ski", AKI_SKI),
        ("rfc5280::ski::intermediate-missing-ski", AKI_SKI),
        ("webpki::aki::root-with-aki-missing-keyidentifier", AKI_SKI),
        ("webpki::aki::root-with-aki-authoritycertissuer", AKI_SKI),
        (
            "webpki::aki::root-with-aki-authoritycertserialnumber",
            AKI_SKI,
        ),
        ("webpki::aki::root-with-aki-all-fields", AKI_SKI),
        ("webpki::aki::root-with-aki-ski-mismatch", AKI_SKI),
        ("rfc5280::serial::too-long", SERIAL),
        ("rfc5280::serial::zero", SERIAL),
        ("webpki::cn::ipv4-hex-mismatch", CN),
        ("webpki::cn::ipv4-leading-zeros-mismatch", CN),
        ("webpki::cn::ipv6-uppercase-mismatch", CN),
        ("webpki::cn::ipv6-uncompressed-mismatch", CN),
        ("webpki::cn::ipv6-non-rfc5952-mismatch", CN),
        ("webpki::cn::punycode-not-in-san", CN),
        ("webpki::cn::utf8-vs-punycode-mismatch", CN),
        ("webpki::cn::not-in-san", CN),
        ("webpki::cn::case-mismatch", CN),
        ("webpki::eku::ee-anyeku", CABF_EKU),
        ("webpki::eku::ee-critical-eku", CABF_EKU),
        // conflicts with rfc5280::eku::ee-without-eku, which passes
        ("webpki::eku::ee-without-eku", CABF_EKU),
        ("webpki::san::public-suffix-multi-label-wildcard-san", PSL),
        (
            "webpki::san::public-suffix-private-namespace-wildcard-san",
            PSL,
        ),
        // conflicts with webpki::nc::permitted-dns-match-noncritical, which passes
        ("rfc5280::nc::permitted-dns-match-noncritical", CRITICALITY),
        ("rfc5280::nc::not-allowed-in-ee-noncritical", PROFILE),
        ("rfc5280::nc::not-allowed-in-ee-critical", PROFILE),
        ("rfc5280::pc::ica-noncritical-pc", CRITICALITY),
        ("rfc5280::san::noncritical-with-empty-subject", CRITICALITY),
        (
            "webpki::san::san-critical-with-nonempty-subject",
            CRITICALITY,
        ),
        ("webpki::malformed-aia", PROFILE),
        ("rfc5280::ca-empty-subject", PROFILE),
        ("rfc5280::san::underscore-dns", UNDERSCORE),
        ("rfc5280::nc::invalid-dnsname-leading-period", LEADING_DOT),
        // conflict with rfc5280::ca-as-leaf, which passes
        ("webpki::ca-as-leaf", CA_LEAF),
        ("webpki::ee-basicconstraints-ca", CA_LEAF),
        ("rfc5280::leaf-ku-keycertsign", KEY_CERT_SIGN_LEAF),
        ("rfc5280::nc::permitted-dn-match", DIRECTORY_NC),
    ]
    .into_iter()
    .collect()
}

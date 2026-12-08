# torajs-x509

X.509 certificate path validation for TLS server certificates, for
`no_std` Rust with no allocator and no unsafe code. The only dependency
is `torajs-crypto`, which provides the hashes and the signature
arithmetic.

The crate contains:

- `der`: a zero-copy reader for the Distinguished Encoding Rules
  (X.690 §10). It reads one TLV at a time and returns sub-slices of the
  input; nested `SEQUENCE`, `SET`, `EXPLICIT` and `IMPLICIT` context tags;
  optional fields; non-negative `INTEGER` (as big-endian bytes or as a
  `u64`), `BOOLEAN`, `NULL`, `OCTET STRING`, `OBJECT IDENTIFIER` (as
  encoded bytes) and `BIT STRING`. Anything that is BER but not DER is
  rejected: indefinite lengths, lengths longer than needed, high tag
  numbers, padded or negative integers, booleans other than `0x00` and
  `0xff`, and non-zero unused bits.
- `UnixTime`: seconds since the Unix epoch, parsed from `UTCTime` and
  `GeneralizedTime` in the only forms RFC 5280 §4.1.2.5 allows in
  certificates (`YYMMDDHHMMSSZ` and `YYYYMMDDHHMMSSZ`).
- `oid`: the object identifiers the crate recognizes, as DER contents
  bytes.
- `verify_signature`: checks a signature given the DER
  `AlgorithmIdentifier`, the DER `SubjectPublicKeyInfo`, the signed bytes
  and the signature, as a certificate carries them.
- `Cert`: an X.509 v3 certificate parsed in place, as a fixed set of
  slices of its DER encoding.
- `ext`: decoders for the basic constraints, key usage and extended key
  usage extensions.
- `ServerName`, `DnsName` and `Cert::verify_is_valid_for_name`: the name
  a client expects, and whether a certificate carries it.
- `NameConstraints`: the name constraints extension and its check over
  the names of a certificate.
- `TrustAnchor`, `Verifier` and `Budget`: certification path building and
  validation from a server certificate (`id-kp-serverAuth`), a client
  certificate (`id-kp-clientAuth`), a document-signing certificate or a
  time-stamping certificate (`id-kp-timeStamping`) to a set of trust
  anchors, with
  limits on the work one validation may do; a valid path comes back as a
  `VerifiedPath`.
- `pkcs8`: a server's private key from its unencrypted PKCS #8 DER
  encoding (`OneAsymmetricKey`, RFC 5958, which includes the
  `PrivateKeyInfo` of RFC 5208): P-256 and P-384 keys as their checked
  scalar and RSA keys (`rsaEncryption` and `id-RSASSA-PSS`) as their
  components, all borrowed from the input.

## Usage

```rust
use torajs_x509::{Cert, Error, ServerName, TrustAnchor, UnixTime, Verifier};

/// Loads the platform's roots once, at start-up.
fn load_roots(ders: &[Vec<u8>], now: UnixTime) -> Vec<TrustAnchor<'_>> {
    // expired, non-CA and malformed roots are left out
    ders.iter()
        .filter_map(|der| TrustAnchor::from_root_cert_der(der, now).ok())
        .collect()
}

/// Checks the certificates a TLS server sent, end entity first.
fn check_server(
    roots: &[TrustAnchor<'_>],
    chain: &[&[u8]],
    host: &str,
    now: UnixTime,
) -> Result<(), Error> {
    let (leaf, intermediates) = chain.split_first().ok_or(Error::BadDer)?;
    let leaf = Cert::parse(leaf)?;
    let name = ServerName::try_from(host)?;
    let path = Verifier::new(roots).verify_server_cert(&leaf, intermediates, &name, now)?;
    // the path found: end entity, intermediates in order, anchor
    let _depth = path.intermediates().len();
    Ok(())
}
```

`now` is the caller's clock as seconds since the Unix epoch
(`UnixTime::from_secs`). The crate reads no clock, opens no file and
never allocates; the roots come from the caller (the platform's store, a
bundled list, or a single pinned root).

## Certificate parsing

`Cert::parse` checks the structure of a certificate and the rules that do
not depend on the rest of a path:

| field | what is checked |
|---|---|
| version | only v3 (RFC 8446 §4.4.2.2 requires X.509v3 in TLS 1.3); v1 and v2 give `UnsupportedCertVersion` |
| `serialNumber` | an `INTEGER`, kept as encoded; sign and length are not checked, as certificates in use break both rules of RFC 5280 §4.1.2.2 |
| `signature` | must equal the outer `signatureAlgorithm` byte for byte (RFC 5280 §4.1.1.2), else `SignatureAlgorithmMismatch`; the algorithm itself is checked when the signature is verified |
| issuer, subject | kept as their whole DER encoding |
| validity | `UTCTime` or `GeneralizedTime`, either for any date, as rustls/webpki and Go accept; RFC 5280 §4.1.2.5 makes the choice by year a rule for the issuing CA |
| `issuerUniqueID`, `subjectUniqueID` | skipped |
| extensions | an empty list is accepted (Go and webpki accept it; RFC 5280 forbids it to issuers); `critical` written out as `FALSE` is accepted; key usage, subject alternative name, basic constraints, name constraints and extended key usage are kept; any other extension is ignored when non-critical; when critical, an authority or subject key identifier gives `CriticalAuthorityKeyIdentifier` / `CriticalSubjectKeyIdentifier` (RFC 5280 §4.2.1.1, §4.2.1.2 forbid it) and anything else `UnsupportedCriticalExtension` (RFC 5280 §4.2) |
| repeated extensions | any `id-ce` (2.5.29) or `id-pe` (1.3.6.1.5.5.7.1) extension with a last arc below 128 (every standard one) appearing twice gives `MalformedExtensions`; other extensions are ignored and not compared, so parsing time stays linear in the certificate size |
| the whole input | no bytes after the certificate, after `tbsCertificate` or inside any field (`TrailingData`) |

Signatures, validity periods, basic constraints, key usage and name
constraints are applied along a path during path validation (see below).
The `ext` decoders:

- `BasicConstraints`: `cA` (an explicit `FALSE`, which DER omits, is
  accepted because certificates in use carry it) and `pathLenConstraint`
  up to 2^64 - 1.
- `KeyUsage`: the nine named bits; bits past `decipherOnly` and trailing
  zero bits (which DER removes) are accepted.
- `ExtendedKeyUsage`: a non-empty list of key purposes (an empty one gives
  `EmptyEkuExtension`). `server_auth` looks for `id-kp-serverAuth` only;
  `anyExtendedKeyUsage` does not count, as in rustls/webpki and BoringSSL
  (Go counts it).

## Server names

`ServerName::try_from(&str)` reads an IPv4 or IPv6 literal (without
brackets) or else a DNS name. `DnsName` accepts:

| rule | accepted | refused |
|---|---|---|
| characters | ASCII letters, digits, `-`, `_` | anything else, including every non-ASCII character: an internationalized name is given as its A-label (`xn--…`) |
| labels | 1 to 63 characters, not starting or ending with `-` | empty labels (`a..b`, a leading dot) |
| length | up to 253 characters, plus one optional trailing dot | longer names |
| last label | not all digits | `192.0.2.1`, `example.123`, so that an address is never read as a DNS name |
| wildcards | — | `*` anywhere |

`_` is outside the RFC 1123 letter-digit-hyphen rule; it is accepted
because certificates in use carry it and Go, BoringSSL and rustls/webpki
accept it. Two `DnsName`s are equal when they differ only in ASCII case
or a trailing dot.

## Host-name matching

`Cert::verify_is_valid_for_name` looks only at the subject alternative
name extension (RFC 9525 §6):

| reference | matches | does not match |
|---|---|---|
| DNS name | a `dNSName` entry equal to it ignoring ASCII case and its trailing dot | an `iPAddress` entry, the subject common name |
| DNS name | `*.example.com` for exactly one label in place of `*` (`www.example.com`) | `example.com`, `a.b.example.com`; `*.com` (a wildcard needs two labels after it); `w*.example.com`, `*w.…`, `www.*.example.com`, `*.*.…` (the wildcard must be the whole leftmost label) |
| IP address | an `iPAddress` entry of the same family, byte for byte | the other family: `192.0.2.1` and `::ffff:192.0.2.1` do not match each other; a `dNSName` spelling the address |

A-labels are compared as ASCII; nothing is decoded. Entries are read in
order and the first match is accepted, so entries after it are not read.
Malformed `dNSName` entries and entries of other types are skipped. A
certificate without the extension, or with no matching entry, gives
`CertNotValidForName`; an empty or malformed extension, an entry whose
identifier is not one of the nine `GeneralName` forms of RFC 5280
§4.2.1.6 (`[0]`, `[3]`, `[4]` and `[5]` constructed, `[1]`, `[2]`, `[6]`,
`[7]` and `[8]` primitive), or an `iPAddress` entry that is neither 4 nor
16 bytes, read before a match, gives `BadDer`.

The subject common name is never used (RFC 9525 §6.1, as in Go and
rustls/webpki). bun and Node fall back to it for a certificate with no
DNS or IP entry, so such a certificate, which the CA/Browser Forum rules
no longer allow, is accepted there and refused here.

## Name constraints

`NameConstraints::from_der` decodes the extension value and checks every
subtree; `NameConstraints::check(&cert, &mut budget)` checks the
certificate's subject (when not empty) and each subject alternative name
entry against it. A name is compared only with bases of its own type; it
must be inside some permitted subtree of its type, when there are any, and
inside no excluded subtree.

| type | what is done |
|---|---|
| `dNSName` | `example.com` covers itself and every name below it by whole labels (not `badexample.com`); `.example.com` covers only the names below it; an empty base covers every name; ASCII case is ignored. A wildcard entry is permitted only when every name it can stand for is, and excluded when any of them is: `*.example.com` falls under an exclusion of `bad.example.com` (CVE-2025-61727). A malformed entry gives `MalformedDnsIdentifier` |
| `iPAddress` | the address under the base's mask; an address of the other family is outside the range. The mask must be a CIDR prefix, and the base 8 or 32 bytes |
| `directoryName` | not compared: any `directoryName` base, permitted or excluded, makes every directory name fail, the non-empty subject included |
| any other type | a name of the same type as a base fails |

An empty subject is not a directory name here, so `directoryName`
constraints do not apply to it (rustls/webpki checks it against them as
well). An `emailAddress` attribute in the subject is not checked against
`rfc822Name` constraints, as in rustls/webpki; RFC 5280 §4.2.1.10 asks
for it, and it is a non-goal of this version. A base or an entry whose
identifier is not one of the nine `GeneralName` forms gives `BadDer`.

A constraint that cannot be applied fails closed whether or not the
extension is critical, which satisfies RFC 5280 §4.2.1.10 ("process the
constraint or reject the certificate"). `from_der` refuses, with
`MalformedNameConstraint`, an extension with neither list, an empty list,
`minimum` or `maximum` present, a `dNSName` base that is not a DNS name
(optionally with a leading dot, never with `*` or a trailing dot), and an
`iPAddress` base of another length or a mask that is not a prefix. Each
comparison of a name with a base takes one from the caller's budget;
`MaximumNameConstraintComparisonsExceeded` stops the check when it runs
out.

## Path validation

`TrustAnchor::from_cert_der` takes the subject, public key and name
constraints of a trusted certificate; it parses like `Cert::parse` but
ignores critical extensions it does not process, since only those three
fields are used (RFC 5280 §6.1.1 (d)). It also keeps the certificate's
`notAfter`, which path validation does not read, so that whoever loads a
set of trusted roots can leave out the expired ones; `TrustAnchor::new`
builds an anchor from the three parts.

`TrustAnchor::from_root_cert_der(der, now)` is the constructor for
loading a store of trusted roots, such as the platform's. It refuses the
roots that BoringSSL refuses as trust anchors, each with its own error:

| root | error |
|---|---|
| fails `Cert::parse`: version other than 3, malformed, or a critical extension the crate does not process | the parse error, among them `UnsupportedCriticalExtension` |
| a critical authority key identifier | `CriticalAuthorityKeyIdentifier` |
| a critical subject key identifier | `CriticalSubjectKeyIdentifier` |
| `now` after `notAfter` | `CertExpired` |
| no basic constraints extension | `RootMissingBasicConstraints` |
| basic constraints without `cA` | `RootNotCa` |
| a key usage extension without `keyCertSign` | `IssuerNotCertSigner` |

`now` is the caller's time at loading. `notBefore` is not compared: a
store is loaded once and used for a long time. A root left out here is
one no path can end at, so validation then fails with `UnknownIssuer`.

`Verifier::new(&anchors)` then checks a server certificate with
`verify_server_cert(&leaf, &intermediates, &name, now)` (see Usage), or
without the name with `verify_chain`, and a client certificate with
`verify_client_cert(&leaf, &intermediates, now)`, which matches no name.
A document-signing certificate is checked with
`verify_document_signing_cert(&leaf, &intermediates, signing_time)`,
which matches no name either, and the certificate of a time-stamping
authority with `verify_time_stamping_cert(&leaf, &intermediates, at)`.
All five return the `VerifiedPath` found: the end entity, the
intermediates from its issuer upwards, and the trust anchor.

`intermediates` are the DER certificates the peer sent, in any order;
unused ones are ignored, and a malformed one is a candidate refused with
its parse error, as in rustls/webpki. Paths are built depth first,
trying anchors before intermediates, and the first valid path is
accepted. A certificate is a candidate issuer of another when its subject
equals the other's issuer byte for byte; a candidate with the subject and
key of a certificate already in the path is skipped, which breaks loops.

| certificate | checked |
|---|---|
| end entity | `notBefore ≤ now ≤ notAfter`; `id-kp-serverAuth` listed if extended key usage is present; the name, by `verify_is_valid_for_name`. Basic constraints and key usage are not read |
| each intermediate | `notBefore ≤ now ≤ notAfter`; basic constraints present with `cA` (else `EndEntityUsedAsCa`); `pathLenConstraint`, when present, at least the number of non-self-issued intermediates below it; `keyCertSign` if key usage is present (else `IssuerNotCertSigner`); `id-kp-serverAuth` if extended key usage is present; its name constraints over the certificates below it |
| trust anchor | its name constraints over the whole path; nothing else: its validity period, basic constraints, key usage and extended key usage are not read, as in rustls/webpki (`from_root_cert_der` checks some of them once, at loading) |
| every link | the child's signature under the issuer's key, by `verify_signature` |

Name constraints apply to every certificate below the constraining one
except self-issued intermediates (RFC 5280 §6.1.3 (b)), and to both the
subject and each subject alternative name entry. Extended key usage is
required to list `id-kp-serverAuth` wherever it is present, the end
entity and every intermediate alike, as in Go and rustls/webpki; a
certificate without the extension is not restricted. The table describes
server certificates; `verify_client_cert` checks the same, with
`id-kp-clientAuth` in place of `id-kp-serverAuth` and no name.

`verify_document_signing_cert` checks the same again, at the signing
time the caller gives rather than the current time (so a certificate
that has expired since it signed passes when given the time it signed
at), with no name, and with a different rule for extended key usage:
where present, it must list one of `anyExtendedKeyUsage`,
`id-kp-emailProtection`, `id-kp-documentSigning` (RFC 9336), Adobe
Authentic Documents Trust (1.2.840.113583.1.1.5) or Microsoft Document
Signing (1.3.6.1.4.1.311.10.3.12). `anyExtendedKeyUsage` counts for this
purpose only. Key usage is not read: whether the signer's key usage must
allow `digitalSignature` or `nonRepudiation` depends on the signature
format, and the caller reads it from `VerifiedPath::end_entity`. Name
constraints are applied as for the other purposes, so a path through a
CA that constrains `directoryName` or `rfc822Name` names fails closed.

`verify_time_stamping_cert` checks the path at the time the caller gives
(usually the `genTime` of the time-stamp token), with no name. The end
entity must have an extended key usage extension that is marked critical
and lists `id-kp-timeStamping` alone, as RFC 3161 §2.3 requires: without
the extension or without that purpose it gives `RequiredEkuNotFound`,
with another purpose besides it `UnexpectedEkuPurpose`, and when not
critical `EkuNotCritical`. Intermediates are held to the rule of the
other purposes: one with extended key usage must list
`id-kp-timeStamping`, critical or not. `anyExtendedKeyUsage` does not
count, and key usage is not read.

A CA certificate, or one whose key usage has `keyCertSign`, is accepted
as the end entity, as BoringSSL (and so bun) and Go accept it;
rustls/webpki refuses both, and OpenSSL refuses the second. Whether the
end entity's key usage allows `digitalSignature`, which a TLS 1.3 server
key needs, is for the caller or the TLS layer to check: path validation
does not know how the key will be used.

Depth is limited to 6 intermediates by default (`with_max_depth`),
counting only non-self-issued ones as RFC 5280 counts path lengths; a
path never holds more than `MAX_PATH_INTERMEDIATES` (8) intermediates in
all, since the path is a fixed array on the stack. The work of one call
is bounded by a `Budget`: by default 100 signature verifications, 200 000
path building steps and 250 000 name constraint comparisons, the limits
of rustls/webpki. Running out ends the search with
`MaximumSignatureChecksExceeded`, `MaximumPathBuildCallsExceeded` or
`MaximumNameConstraintComparisonsExceeded`.

In practice the signature limit binds first: a path is extended only past
a candidate whose signature verified, so one call takes at most the
signature limit plus one building steps (101 by default), never near the
200 000 allowed. Each step parses every certificate in `intermediates`
again and compares its subject, so the work of a call also grows with how
many intermediates the peer sent and how large they are; the TLS layer
has to limit the size of the Certificate message it accepts.

When no path is valid, the error is the first one met in depth-first
order that is not `UnknownIssuer`, or `UnknownIssuer` if every refusal
was. A candidate issuer that passes its own checks but has nothing above
it also counts as `UnknownIssuer`, so a path that reaches a missing
issuer halfway reports `UnknownIssuer` unless some other candidate was
refused for a reason of its own.

## Signature verification

`verify_signature(alg, spki, msg, sig)` accepts:

| algorithm | parameters | keys |
|---|---|---|
| `ecdsa-with-SHA256` / `SHA384` / `SHA512` | absent (RFC 5758 §3.2) | P-256 or P-384 |
| `sha256WithRSAEncryption` / `sha384…` / `sha512…` | `NULL`, or absent (RFC 4055 §5) | RSA, 1024 to 4096 bits |
| `id-RSASSA-PSS` | hash SHA-256 / 384 / 512, MGF1 over the same hash, salt as long as the hash, trailer field 1 (RFC 4055 §3.1) | RSA, 1024 to 4096 bits |

Everything else is refused with `UnsupportedSignatureAlgorithm`. MD5 and
SHA-1, in any form, are refused because the specifications forbid them
(RFC 8446 §4.4.2.4, CA/Browser Forum Baseline Requirements §7.1.3.2).
SHA-224, Ed25519, P-521 and RSASSA-PSS parameters of any other shape are
not yet supported.

An ECDSA identifier that carries `NULL` parameters is refused, as RFC 5758
§3.2 requires them to be absent. Chromium and rustls/webpki refuse it too;
BoringSSL (and so bun) accepts it for compatibility, so some certificates
that verify there do not verify here. This is a known compatibility point
to watch.

Any accepted hash goes with any accepted curve: P-256 with SHA-384 or
SHA-512 and P-384 with SHA-256 or SHA-512 are accepted at this layer. The
stricter pairing that TLS 1.3 requires (RFC 8446 §4.2.3) and the Baseline
Requirements are left to the caller's policy, like a minimum RSA modulus
size.

Accepted public keys:

- `id-ecPublicKey` with a `namedCurve` of `secp256r1` or `secp384r1`.
  Explicit curve parameters are refused (RFC 5480 §2.1.1). Points may be
  uncompressed or compressed (RFC 5480 §2.2 requires the first and allows
  the second); either must lie on the curve.
- `rsaEncryption` with `NULL` parameters (RFC 4055 §1.2) and an
  `RSAPublicKey` of two non-negative DER integers, with a modulus of 1024
  to 4096 bits. The crate sets no stricter floor: the Baseline
  Requirements ask for 2048 bits (§6.1.5), and where that applies is the
  caller's policy.
- Keys identified by `id-RSASSA-PSS` are not yet supported and are refused
  with `UnsupportedPublicKey`, as rustls/webpki does. RSA moduli above
  4096 bits are not yet supported either.

An algorithm that does not apply to the key (ECDSA with an RSA key, RSA
with an EC key) gives `UnsupportedSignatureAlgorithmForPublicKey`; a
malformed or non-matching signature gives `InvalidSignatureForPublicKey`.

## Design

The crate performs no I/O, has no global state and never reads a clock.
The current time, which path validation needs to check validity periods,
is a `UnixTime` passed in by the caller.

Time parsing follows RFC 5280 §4.1.2.5:

- `UTCTime` years 50 to 99 are 1950 to 1999, 00 to 49 are 2000 to 2049.
- The trailing `Z` and the seconds are required; fractional seconds and
  time-zone offsets are rejected.
- Months, days (including 29 February in leap years), hours 0 to 23,
  minutes and seconds 0 to 59 are checked. A leap second (`60`) is
  rejected, since seconds since the epoch do not count leap seconds.
- Moments before 1970-01-01T00:00:00Z are rejected with `BadDerTime`
  rather than clamped to zero.

The rule that dates from 1950 to 2049 must use `UTCTime` is not enforced,
neither by `der` nor by certificate parsing (see above).

## Security model

- Every input is untrusted. Certificates, extensions and keys are read
  through the DER reader, which checks each length against the input
  left and refuses anything that is not DER; a malformed input gives an
  `Error`, and `Cert::parse` copies nothing.
- `#![forbid(unsafe_code)]`, no allocation, no global state, no I/O and
  no clock. The time is the caller's: a wrong clock makes expired
  certificates valid.
- The work of one validation is bounded by a `Budget` (100 signature
  verifications, 200 000 path building steps, 250 000 name constraint
  comparisons by default) and the path by `MAX_PATH_INTERMEDIATES`, on
  the stack. Each step parses the peer's intermediates again, so the TLS
  layer must also bound the size of the Certificate message.
- Anything the crate cannot apply fails closed: an unknown critical
  extension refuses the certificate (except in a trust anchor built with
  `TrustAnchor::from_cert_der`, which ignores it as described above), and
  a name constraint of a type it
  does not compare (`directoryName`, `uniformResourceIdentifier`,
  `rfc822Name`, others) refuses every name of that type.
- Only certificates and public keys are processed, all public data, so
  the code is not written to run in constant time.
- Policy is the caller's: a minimum RSA modulus size, the pairing of
  curves and hashes that TLS 1.3 requires (RFC 8446 §4.2.3), whether the
  end entity's key usage allows `digitalSignature`, and revocation.
- Tests run over x509-limbo, Project Wycheproof and certificates made
  with OpenSSL (see Testing). The parsers have not been fuzzed.

## Non-goals

Not done by this crate, with what happens instead:

- CRL and OCSP revocation checking, and Certificate Transparency: a
  revoked or unlogged certificate is accepted.
- Certificate policies and policy constraints: not read; a critical
  policy extension gives `UnsupportedCriticalExtension`.
- Comparing `directoryName` name constraints: any such constraint fails
  every subject it would apply to. `emailAddress` attributes of the
  subject are not checked against `rfc822Name` constraints.
- The subject common name as a host name: only the subject alternative
  name is matched (RFC 9525 §6.1), so a certificate with no DNS or IP
  entry fails with `CertNotValidForName`, where bun and Node fall back to
  the common name.
- Ed25519, P-521 and SHA-224 signatures, keys identified by
  `id-RSASSA-PSS`, and RSA moduli above 4096 bits:
  `UnsupportedSignatureAlgorithm` or `UnsupportedPublicKey`. MD5 and SHA-1
  are refused by design.
- Matching issuers by authority and subject key identifiers: issuers are
  found by subject name, byte for byte.
- Encrypted PKCS #8 keys (`EncryptedPrivateKeyInfo`), PEM, Ed25519 and
  P-521 private keys, multi-prime RSA keys, and checking that an RSA
  private key is consistent (`n = p q` and so on):
  `pkcs8::OneAsymmetricKey::from_der` gives `BadDer`,
  `UnsupportedPrivateKeyAlgorithm` or `MultiPrimeRsaPrivateKey`, or does
  not look.

### Known differences from x509-limbo

The kinds of case where the result differs from what x509-limbo expects,
with what BoringSSL (which bun uses) and rustls/webpki do:

| kind | here | BoringSSL | rustls/webpki |
|---|---|---|---|
| trust anchor with non-critical basic constraints, an extended key usage, or an RSA modulus that is not a multiple of 8 bits (3) | accepted | accepts | accepts |
| RSA key below 2048 bits in the root (1) or the end entity (1) | accepted: signatures verify with 1024 to 4096 bits; a floor belongs to the TLS policy | accepts | refuses the root's signatures, accepts the end entity |
| P-192 or DSA end-entity key (2) | the chain is accepted; the key is not supported, so a TLS handshake signed with it fails | accepts | accepts |
| key identifiers, serial number form, the subject common name, CA/Browser Forum extended key usage rules, the public suffix list, extension criticality and other profile rules, `_` in a `dNSName`, a leading-dot `dNSName` constraint, an RSA end-entity modulus that is not a multiple of 8 bits (37) | not checked, accepted | accepts | accepts |
| CA certificate (2) or `keyCertSign` (1) in the end entity | accepted | accepts | refuses a CA, accepts `keyCertSign` |
| `directoryName` constraint that permits the subject (1) | refused: directory names are not compared, so any `directoryName` constraint fails closed | accepts | refuses |

The test runner loads each case's trusted roots with
`TrustAnchor::from_root_cert_der` at the case's validation time, as a
TLS client loads its root store, so the six cases whose root BoringSSL
refuses (expired, no basic constraints, `cA` with a key usage lacking
`keyCertSign`, an unknown critical extension, a critical authority or
subject key identifier) are refused and match the corpus. The last row
is a compatibility gap with BoringSSL. Each case is listed in the
x509-limbo results under Testing.

## Testing

Tests cover the X.690 §10 restrictions (indefinite and non-minimal
lengths, negative and padded integers, BER booleans, unused bits, trailing
bytes), the RFC 5280 time forms and their boundaries, and a walk over a
real certificate (ISRG Root X1, `tests/data/isrg-root-x1.der`) whose
validity dates are compared with the output of `openssl x509 -dates`
and whose self-signature is checked with `verify_signature`. `Cert::parse`
is checked field by field against that walk and the offsets printed by
`openssl asn1parse`.

Certificate parsing also runs over certificates made with OpenSSL (the
commands are in `tests/data/certs/gen.sh`): a root, an intermediate and a
leaf, each checked field by field and by its signature against its
issuer's key; a leaf without `serverAuth`, one with an empty extended key
usage, one with an unknown critical and one with an unknown non-critical
extension; a version 1 certificate; a certificate with extended key usage
twice; and one whose inner and outer signature algorithms differ. Validity
periods in both `UTCTime` and `GeneralizedTime` are covered. Certificates
assembled in the tests from the leaf's fields cover the version field,
unique identifiers, an empty extension list, `critical` written out, and
repeated extensions under `id-ce`, `id-pe` and elsewhere. The extension
decoders are also run over hand-encoded values.

Server names, host-name matching and name constraints run over
certificates assembled in the tests with chosen subjects and subject
alternative names: tables of (presented name, reference name, result)
covering the RFC 9525 / RFC 6125 wildcard rules, ASCII case, trailing
dots, A-labels, malformed entries and IPv4 against IPv4-mapped IPv6
addresses; and tables of (permitted bases, excluded bases, presented name,
result) covering both `dNSName` base forms, wildcard entries against
permitted and excluded subtrees, IP ranges of both families, masks that
are not prefixes, `directoryName` and other types failing closed, the
structural rules of the extension and the comparison budget.

Path validation runs over the OpenSSL-made root, intermediate and
leaves: a valid chain and name, intermediates in any order with
duplicates, unrelated and malformed entries, missing issuers, the
validity boundaries, extended key usage, a wrong anchor key, depth and
budget limits, anchor name constraints, a CA certificate as the end
entity, and the error a malformed intermediate gives. Loading roots with
`from_root_cert_der` is tested on each refusal over assembled
certificates, at the `notAfter` boundary, and on the roots of the six
x509-limbo cases above, each with its expected error.

The purpose a path is validated for runs over a second OpenSSL-made set
(the commands are in `tests/data/certs/purpose/gen.sh`): leaves and
intermediates that share their subject and key and differ only in
extended key usage (none, `clientAuth`, `serverAuth`, both for leaves,
and `anyExtendedKeyUsage`), validated as server and as client
certificates, with the end entity and the intermediate varied in turn.
A third set (`tests/data/certs/docsign/gen.sh`) does the same for
document signing: each purpose that allows it and several that do not
(`serverAuth`, `clientAuth`, `codeSigning`, `timeStamping`), the signing
time at and past each validity boundary, a leaf that has long expired
checked at the time it signed, and the server and client entry points
refusing the same certificates. A fourth (`tests/data/certs/timestamping/gen.sh`)
covers time stamping: a compliant time-stamping certificate, one whose
extension is not critical, one with a second purpose, without the
extension, with `anyExtendedKeyUsage` or `serverAuth` only, intermediates
with and without `timeStamping`, and the validity boundaries.

It also runs over the x509-limbo corpus
(https://github.com/C2SP/x509-limbo, Apache-2.0). The 183 server cases
outside the `bettertls` namespace, which is generated name-constraint
data, are vendored in `tests/data/limbo/limbo-subset.json` with the
license in `tests/data/limbo/LICENSE`, and run on every test run. The
full corpus (41.8 MB, file SHA-256
`611e337b9fb477b927bae65434650692cb9d2070ff5b05f975d0403510acd4de`,
taken on 2026-11-01 from the main branch at
`1080e565f26e544bbe9cf99953be8a57c08e7e20`) is not vendored; an ignored
test reads it from the path in `LIMBO_JSON`. Cases for client
certificates, CRLs, live network chains and ML-DSA are out of scope,
which leaves 9755. Of those, every case that expects success is accepted
except 1, and every case that expects failure is refused except 47; all
48 are listed in `tests/limbo/known.rs` with the reason, and the run fails
if any other case differs from its expectation, a listed one starts to
match it, or a listed one is no longer in the corpus. The 1 refused is a
`directoryName` constraint that would permit the subject. The 47 accepted
are the kinds in the table under Known differences from x509-limbo:
trust anchor requirements (3), RSA keys below 2048 bits (2), P-192 and DSA end-entity keys (2),
rules this crate does not enforce (37), and a CA certificate or
`keyCertSign` in the end entity (3); three of them are expected the other
way by a conflicting case in the corpus (`rfc5280::eku::ee-without-eku`,
`webpki::nc::permitted-dns-match-noncritical`, `rfc5280::ca-as-leaf`).

Signature verification runs over Project Wycheproof vectors, building the
`AlgorithmIdentifier` from each test group and taking the group's
`publicKeyDer` as the `SubjectPublicKeyInfo`: ECDSA P-256 and P-384 with
SHA-256, SHA-384 and SHA-512 (five files), RSASSA-PKCS1-v1_5 at 2048, 3072
and 4096 bits with each hash (nine files), and RSASSA-PSS (nine files,
including `rsa_pss_misc_test.json`, whose groups outside the accepted
parameter shape must all be refused). The `SubjectPublicKeyInfo` parser is
also run over `ecdh_secp256r1_test.json`: every valid key must be accepted
and give the expected shared secret, every invalid one and every
BER-encoded one must be refused. The ECDSA P-256 / SHA-256, P-384 /
SHA-384, RSA PKCS #1 v1.5 and most RSASSA-PSS files are read from the
`torajs-crypto` crate's test data.

PKCS #8 parsing runs over keys made with OpenSSL (the commands are in
`tests/data/pkcs8/gen.sh`): P-256, P-384 and RSA-2048 keys from
`openssl genpkey`, a SEC1 and a PKCS #1 key converted with `openssl pkcs8
-topk8 -nocrypt`, RSASSA-PSS keys with and without parameters, and an
Ed25519 key, which must be refused. Each elliptic-curve scalar must give
the public key OpenSSL wrote next to it. Keys rebuilt in the tests from
those parts, with one field changed, give each error of the parser:
lengths, trailing bytes, versions, padded and negative integers, a v1 key
with a public key, a curve in the `ECPrivateKey` other than the
algorithm's, scalars of the wrong length, zero or not below the order,
zero RSA components, multi-prime keys, algorithm parameters, and public
keys that do not decode or belong to another key.

The test data lives in the source repository and is not part of the
published package.

## Minimum supported Rust version

Rust 1.88.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

# torajs-x509

X.509 building blocks for `no_std` Rust with no allocator and no unsafe
code. The only dependency is `torajs-crypto`, which provides the hashes
and the signature arithmetic.

This version contains the lowest layers of an X.509 certificate verifier:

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

## Usage

```rust
use torajs_x509::UnixTime;
use torajs_x509::der::Reader;

// Validity ::= SEQUENCE { notBefore UTCTime, notAfter GeneralizedTime }
let mut input = vec![0x30, 0x20, 0x17, 0x0d];
input.extend_from_slice(b"490101000000Z");
input.extend_from_slice(&[0x18, 0x0f]);
input.extend_from_slice(b"20500101000000Z");

let (not_before, not_after) = Reader::read_all(&input, |r| {
    r.read_sequence(|r| Ok((r.read_time()?, r.read_time()?)))
})
.unwrap();
assert_eq!(not_before, UnixTime::from_secs(2_493_072_000));
assert_eq!(not_after, UnixTime::from_secs(2_524_608_000));
```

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
The current time, when a later version needs it to check validity
periods, is a `UnixTime` passed in by the caller.

Time parsing follows RFC 5280 §4.1.2.5:

- `UTCTime` years 50 to 99 are 1950 to 1999, 00 to 49 are 2000 to 2049.
- The trailing `Z` and the seconds are required; fractional seconds and
  time-zone offsets are rejected.
- Months, days (including 29 February in leap years), hours 0 to 23,
  minutes and seconds 0 to 59 are checked. A leap second (`60`) is
  rejected, since seconds since the epoch do not count leap seconds.
- Moments before 1970-01-01T00:00:00Z are rejected with `BadDerTime`
  rather than clamped to zero.

The rule that dates from 1950 to 2049 must use `UTCTime` belongs to
certificate parsing and is not enforced by `der` itself.

## Non-goals of this version

Certificate parsing, path validation and host-name matching come in later
versions, and so may SHA-224, Ed25519 and P-521 signatures,
RSA-PSS-restricted public keys and RSA moduli above 4096 bits, which are
not yet supported. Out of scope altogether: CRL and OCSP revocation
checking, Certificate Transparency, certificate policies, `directoryName`
name constraints, and matching host names against the subject common name.

## Testing

Tests cover the X.690 §10 restrictions (indefinite and non-minimal
lengths, negative and padded integers, BER booleans, unused bits, trailing
bytes), the RFC 5280 time forms and their boundaries, and a walk over a
real certificate (ISRG Root X1, `tests/data/isrg-root-x1.der`) whose
validity dates are compared with the output of `openssl x509 -dates`
and whose self-signature is checked with `verify_signature`.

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

The test data lives in the source repository and is not part of the
published package.

## Minimum supported Rust version

Rust 1.88.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

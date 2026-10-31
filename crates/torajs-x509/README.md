# torajs-x509

X.509 building blocks for `no_std` Rust with no dependencies, no allocator
and no unsafe code.

This version contains the lowest layer of an X.509 certificate verifier:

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
versions. Out of scope altogether: CRL and OCSP revocation checking,
Certificate Transparency, certificate policies, `directoryName` name
constraints, Ed25519 and P-521 signatures, and matching host names
against the subject common name.

## Testing

Tests cover the X.690 §10 restrictions (indefinite and non-minimal
lengths, negative and padded integers, BER booleans, unused bits, trailing
bytes), the RFC 5280 time forms and their boundaries, and a walk over a
real certificate (ISRG Root X1, `tests/data/isrg-root-x1.der`) whose
validity dates are compared with the output of `openssl x509 -dates`.

## Minimum supported Rust version

Rust 1.88.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

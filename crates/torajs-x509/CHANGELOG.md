# Changelog

All notable changes to `torajs-x509` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `der`: `Reader` over DER input (`new`, `read_all`, `finish`,
  `is_empty`, `remaining`, `peek`, `read_tlv`, `read`, `read_encoded`,
  `read_optional`, `read_nested`, `read_sequence`, `read_set`,
  `read_explicit`, `read_optional_explicit`, `read_nonnegative_integer`, `read_u64`,
  `read_bool`, `read_null`, `read_octet_string`, `read_oid`,
  `read_bit_string`, `read_bit_string_bytes`, `read_time`); `Tag` with the
  universal tag constants and `context_constructed` / `context_primitive`;
  `BitString`.
- `UnixTime` (`from_secs`, `as_secs`, `from_utc_time`,
  `from_generalized_time`).
- `Error` (`BadDer`, `BadDerTime`, `TrailingData`), non-exhaustive.

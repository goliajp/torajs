# Changelog

All notable changes to `torajs-flate` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `inflate`: `Inflate`, a streaming DEFLATE (RFC 1951) decoder over
  caller-supplied input and output slices, with `Progress`, `Status`,
  `InflateError` and `LayoutError`. The state is `#[repr(C)]` with integer
  fields only and no padding; all-zero bytes are a valid state that has
  not been reset, and `Inflate::SIZE` is its exact size.
  `Inflate::from_zeroed` and `Inflate::from_bytes_mut` borrow the state
  from caller memory. Errors stick until `Inflate::reset`.
- `Format`: `Raw`, `Zlib` (RFC 1950) and `Gzip` (RFC 1952). The decoder
  checks the zlib header (method 8, window, check bits, no preset
  dictionary) and the Adler-32 trailer, and the gzip header (magic,
  method, reserved flags, `FEXTRA` / `FNAME` / `FCOMMENT` skipped,
  `FHCRC` checked) and the CRC-32 and `ISIZE` trailer.
- `Flush`: `Flush::More` or `Flush::Finish`, whether input follows a
  call's input.
- `InflateError::TrailingData` for input after the end of the stream in
  every format, including a second gzip member.
- `crc32`: `crc32`, `Crc32`; slicing-by-8 tables computed at compile time
  and an AArch64 path on the CRC32 instructions.
- `adler32`: `adler32`, `Adler32`.
- `cpu`: `CpuFeatures` and `Feature`.

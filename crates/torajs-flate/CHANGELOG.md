# Changelog

All notable changes to `torajs-flate` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `inflate`: `Inflate`, a streaming DEFLATE (RFC 1951) decoder over
  caller-supplied input and output slices, with `InflateError`. The state is `#[repr(C)]` with integer
  fields only and no padding; all-zero bytes are a valid state that has
  not been reset, and `Inflate::SIZE` is its exact size.
  `Inflate::from_zeroed` and `Inflate::from_bytes_mut` borrow the state
  from caller memory. Errors stick until `Inflate::reset`.
- `Format`: `Raw`, `Zlib` (RFC 1950) and `Gzip` (RFC 1952). The decoder
  checks the zlib header (method 8, window, check bits, no preset
  dictionary) and the Adler-32 trailer, and the gzip header (magic,
  method, reserved flags, `FEXTRA` / `FNAME` / `FCOMMENT` skipped,
  `FHCRC` checked) and the CRC-32 and `ISIZE` trailer.
- `deflate`: `Deflate`, a streaming DEFLATE encoder of the same three
  formats, with `Level` (0 to 9) and `DeflateError`. Matches are found
  on hash chains: greedily at levels 1 to 3 and with lazy evaluation at
  7 to 9 (zlib's parameters), and at 4 to 6 on a four-byte hash with one
  search past each match (zlib-ng's medium walk); each block is written
  as the shortest of stored, fixed-Huffman and dynamic-Huffman with code
  lengths limited to 15 bits. The state has the same memory contract as
  `Inflate` (`Deflate::SIZE`, `from_zeroed`, `from_bytes_mut`, sticky
  errors).
- `Flush`: `Flush::More` or `Flush::Finish`, whether input follows a
  call's input.
- `Progress`, `Status` and `LayoutError`, shared by both directions.
- `InflateError::TrailingData` for input after the end of the stream in
  every format, including a second gzip member.
- `crc32`: `crc32`, `Crc32`; slicing-by-8 tables computed at compile time
  and an AArch64 path on the CRC32 instructions.
- `adler32`: `adler32`, `Adler32`.
- `cpu`: `CpuFeatures` and `Feature`.

### Fixed

- `inflate`: `Inflate::inflate` returns `Status::Done` from the call that
  writes the last byte of output when the end-of-block code and any zlib
  or gzip trailer are in the input, instead of `Status::NeedOutput`
  followed by a further call.

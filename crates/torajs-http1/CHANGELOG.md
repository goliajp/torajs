# Changelog

All notable changes to `torajs-http1` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-11-28

### Added

- `RequestHead::parse` and `ResponseHead::parse`: incremental parsing of
  heads, with `Limits` on the head size, the parsed start line, `Headers`,
  `body_kind` and `keep_alive`. A higher `HTTP/1.x` minor version reads as
  `HTTP/1.1`; an HTTP/1.0 response with `Transfer-Encoding` does not keep
  the connection alive; a `chunked` coding with parameters is rejected.
- `RequestHead::host`: the `Host` value when there is exactly one.
- `BodyDecoder`: `Content-Length`, chunked and read-to-close bodies,
  incremental. `BodyDecoder::with_limits` bounds one chunk's extensions
  and the trailer section (`Limits::max_chunk_ext_len`,
  `Limits::max_trailer_len`, 16 KiB each by default), past which decoding
  fails with `Error::ChunkExtensionTooLarge` or `Error::TrailersTooLarge`.
- `encode_request_head`, `encode_response_head`, `encode_chunk` and
  `encode_last_chunk`, with `Framing`.
- `Error` and `EncodeError`.

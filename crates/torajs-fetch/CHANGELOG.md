# Changelog

All notable changes to `torajs-fetch` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- `__torajs_fetch_sync` returns the Promise instead of the bare
  Response: fulfilled with the Response, or rejected with a TypeError
  on a host whose runtime provides no HTTP client (Linux). The libcurl
  calls moved into `torajs-syscall`'s host layer.
- A network error (refused connection, unresolved host, TLS or
  transport failure) rejects the Promise with a TypeError instead of
  fulfilling it with a status-0 Response.

### Removed

- The `wasm32-wasi` empty-body branch, which no target compiled.

## [0.1.0] - 2026-05-24

### Added

- Initial release, replacing the previous C implementation.
- `__torajs_fetch_sync(url) -> *mut c_void` — synchronous HTTP
  GET via libcurl-easy. Returns a Response heap block on success
  (status + body Str); empty-body Response with status 0 on
  network errors.
- `__torajs_response_drop(p)` — decrement body Str refcount + free
  the Response block.
- Native target uses libcurl (`#[link(name = "curl")]`); wasm32-
  wasi target degrades to empty-body Response shape.

# Changelog

All notable changes to `torajs-target` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Isa`, `Os`, `Env`, `Format`, `Profile` and `Status`, the dimensions
  of a target.
- `TargetSpec` and `TABLE`, one row per known triple:
  `aarch64-apple-darwin`, `aarch64-unknown-linux-musl`,
  `x86_64-unknown-linux-musl`, `x86_64-apple-darwin` and
  `x86_64-pc-windows-msvc` implemented; `wasm32-wasip2` and
  `wasm32-unknown-unknown` planned.
- `Target`, a row of `TABLE`, with `parse` / `FromStr`, `host`,
  `Display` (the triple) and one accessor per dimension; `implemented`
  iterates the implemented targets and `Implemented` lists their
  triples for messages.
- `TargetError` (`Display`, `core::error::Error`, `#[non_exhaustive]`).
- `Capability` (`fs-read`, `fs-write`, `net-out`, `net-listen`, `env`,
  `spawn`, `ffi`), `CapabilitySet` and `Profile::available`.

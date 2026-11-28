# Changelog

All notable changes to `torajs-url` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-11-28

### Added

- `Url::parse` and the `URL` interface's getters: `href`, `protocol`,
  `username`, `password`, `host`, `hostname`, `port`, `pathname`,
  `search`, `hash`, and `origin`, which returns an `Origin` (tuple or
  opaque) and fails with `IdnaUnsupported` when a `blob` URL's inner
  host is undecided.
- The `URL` interface's setters, which run the basic URL parser with a
  state override: `set_href`, `set_protocol`, `set_username`,
  `set_password`, `set_host`, `set_hostname`, `set_port`,
  `set_pathname`, `set_search`, `set_hash`, and
  `set_query_serialized` for a change made through `URLSearchParams`.
- `ParseError`, including `IdnaUnsupported` for domains that need
  UTS #46 processing.
- `percent`: the percent-encode sets, percent-encoding and
  percent-decoding.
- `form`: `application/x-www-form-urlencoded` parsing and serializing,
  of a whole list and of one name or value (`form::decode`,
  `form::encode`).

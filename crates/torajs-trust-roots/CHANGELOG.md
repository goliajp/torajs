# Changelog

All notable changes to `torajs-trust-roots` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-11-28

### Added

- `pem::decode`: the `CERTIFICATE` blocks of a PEM text, as Go's
  `CertPool.AppendCertsFromPEM` accepts them.
- `DerSet` (`new`, `insert`, `contains`, `len`, `is_empty`, `iter`,
  `into_vec`, `IntoIterator`, `Extend`, `FromIterator`) and its `Iter`:
  DER encodings, each kept once, in the order first inserted.
- `Fs` and `FsError`: the file operations the Linux probe needs,
  supplied by the caller.
- `linux::load`, `linux::CERT_FILES`, `linux::CERT_DIRS`: the bundle files
  and certificate directories Go's `crypto/x509` probes, with
  `SSL_CERT_FILE` and `SSL_CERT_DIR` passed in by the caller.
- `trust_settings`: `Constraint` (`tls_server`, `other_policy`),
  `Settings` (`decide`), `Decision`, `Merge` and the `RESULT_*` values:
  how the user, admin and system trust settings of macOS decide a root.
- `darwin::load` and `darwin::Error` (macOS only): the trusted roots of
  the three trust domains, through the Security framework opened with
  `dlopen`. Each usage constraint of a non-empty trust settings array is
  read (policy name and result), so a root a user or administrator
  explicitly trusts is kept; `darwin::Error::Key` when the keys for that
  reading cannot be created.

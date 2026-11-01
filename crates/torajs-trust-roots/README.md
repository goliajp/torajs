# torajs-trust-roots

The platform's trusted root certificates, as DER, for a TLS client that
validates server certificates itself.

- `#![no_std]` with `alloc`, no dependencies.
- Linux: the bundle files and certificate directories that Go's
  `crypto/x509` probes, through a file system the caller supplies.
- macOS: the trust settings of the user, admin and system domains, read
  through the Security framework, which is opened with `dlopen` only when
  roots are loaded.
- Output: DER encodings, each once, in the order first found. Nothing is
  parsed; the caller parses each one and decides which to keep.

## Linux

```rust,ignore
use torajs_trust_roots::{DerSet, linux};

let mut roots = DerSet::new();
linux::load(&mut fs, ssl_cert_file, ssl_cert_dir, &mut roots);
```

`fs` implements `Fs` (`read_file`, `read_dir`) over whatever system call
layer the program has; `ssl_cert_file` and `ssl_cert_dir` are the values of
the environment variables `SSL_CERT_FILE` and `SSL_CERT_DIR`, or `None`.

| step | source | rule |
|---|---|---|
| 1 | `SSL_CERT_FILE`, else `linux::CERT_FILES` (6 paths) | the first file that can be read is decoded; the rest are not read |
| 2 | `SSL_CERT_DIR` split on `:`, else `linux::CERT_DIRS` (2 paths) | every entry of every readable directory is read and decoded |

An empty variable counts as unset. Files are decoded by `pem::decode`:
`-----BEGIN CERTIFICATE-----` blocks with standard base64; blocks with
another label, with headers or with malformed base64 are skipped.

## macOS

```rust,ignore
let roots = torajs_trust_roots::darwin::load()?;
```

The domains are read in the order user, admin, system, and the first one
that decides a certificate wins. Within a domain, no trust settings or an
empty settings array means trusted; otherwise the first usage constraint
for TLS server authentication with a `kSecTrustSettingsResult` of
`TrustRoot` / `TrustAsRoot` trusts and one of `Deny` refuses.
`trust_settings` holds this decision apart from the framework calls, so
it is tested on every platform.

Each constraint is read as security-framework reads it for
rustls-native-certs: it applies to TLS server authentication unless its
`kSecTrustSettingsPolicyName` names a policy other than `sslServer`, and
its `kSecTrustSettingsResult` is read as an integer. A null entry in the
array, or a result that is not an integer, refuses the certificate.

The crate resolves twelve symbols, the complete set it is allowed:
`SecTrustSettingsCopyCertificates`, `SecTrustSettingsCopyTrustSettings`,
`SecCertificateCopyData`, `CFArrayGetCount`, `CFArrayGetValueAtIndex`,
`CFDataGetBytePtr`, `CFDataGetLength`, `CFRelease`,
`CFStringCreateWithCString`, `CFDictionaryGetValue`, `CFNumberGetValue` and
`CFEqual`.

## Security model

- `unsafe` is denied crate-wide and allowed only in `darwin`, around
  `dlopen`, `dlsym` and the twelve framework calls; each CoreFoundation
  object it copies is released once, when dropped.
- A macOS load fails as a whole when a domain cannot be listed or one of
  its certificates cannot be read, rather than skipping it: a skipped
  domain could hide a `Deny` that a later domain's trust would override.
- File contents are untrusted: PEM blocks that do not decode are skipped,
  and the decoded bytes are not interpreted. Whether each one is a usable
  root is for the X.509 parser to decide.

## Non-goals

- A process-wide cache of the loaded roots, and a replacement that loads
  nothing when network access is denied: both belong to the runtime that
  calls this crate.
- Parsing certificates, or leaving out expired or non-CA roots: the
  caller does that with an X.509 parser (`torajs-x509`'s
  `TrustAnchor::from_root_cert_der`).
- Windows, and other Unix systems' paths.
- Apple's own evaluation (`SecTrustEvaluateWithError`), with its
  certificate transparency and distrust policies.
- Bundled roots: when the platform has none, the result is empty.

## License

Licensed under either of

- Apache License, Version 2.0
- MIT license

at your option.

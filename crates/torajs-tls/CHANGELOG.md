# Changelog

All notable changes to `torajs-tls` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-11-28

### Changed

- `server::Connection::peer_signature_algorithms` (breaking) returns an
  empty list unless `keep_peer_signature_algorithms` gave the
  connection a store, and `server::MAX_PEER_SIGNATURE_ALGORITHMS` is
  removed: a server connection no longer holds a fixed array of 64 code
  points whether or not it asks for them.
- `server::ServerConfig::certificate_chain` and `key` (breaking) are
  replaced by `credentials`, which lists each chain and key as a
  `server::Credential`. `ServerConfig::new` refuses with
  `Error::InvalidConfig` an end-entity certificate whose key usage
  extension does not allow `digitalSignature`, which a
  `CertificateVerify` needs.
- A client or server connection refuses a handshake message as soon as
  its header comes when the handshake does not take its type at that
  point, with `Error::UnexpectedMessage` (`unexpected_message`), rather
  than once the message is whole or the receive buffer is full.
- A received handshake message too long for the receive buffer ends the
  connection with `Error::HandshakeMessageTooLarge`
  (`illegal_parameter`) instead of `Error::BufferTooSmall`
  (`internal_error`): as soon as its header comes when it is longer
  than the buffer less one record's overhead, else when it does not fit
  with the record that brings its rest. `Error::BufferTooSmall` remains
  for a receive buffer too small for a record after the first bytes of
  a message header.
- The `Display` texts of `Error::Certificate`,
  `Error::UnsupportedCertificate` and `Error::UnsupportedExtension` say
  "peer" instead of "server", since a server reports them for a client.
- `client::ServerCertVerifier::verify_server_cert` (breaking) returns
  `Result<(), Rejection>` instead of `Result<(), torajs_x509::Error>`,
  so that a verifier can refuse a chain for a reason of its own and name
  the alert. An X.509 error converts with `?` or `From` and is reported
  as before: `Error::Certificate` with the same alert.
- The `Display` texts of `Error::InvalidConfig`,
  `Error::IllegalParameter`, `Error::MissingExtension` and
  `Error::ProtocolVersion` no longer say that the server sent the
  message, since a server reports them too.
- The `Display` texts of `Error::ProtocolVersion` and
  `Error::UnsupportedCertificate` no longer name TLS 1.3, since a TLS 1.2
  connection reports them too.
- `AlertDescription::from(100)` is `AlertDescription::NoRenegotiation`,
  where it was `AlertDescription::Unknown(100)`.

### Added

- Client certificate authentication in the TLS 1.3 handshake.
  `client::ClientHello::with_credential` makes a client that answers a
  `CertificateRequest` with the chain of a `Credential` and a
  `CertificateVerify` signed with ECDSA or RSASSA-PSS, in as many
  records as the server's `record_size_limit` asks for;
  `client::Connection::local_signature_scheme` and
  `client::Established::local_signature_scheme` tell which scheme
  signed. A request that lists no scheme the credential signs with ends
  the handshake with `Error::HandshakeFailure`. A client made with
  `ClientHello::new` sends the bytes it sent before, and so does one
  with a credential when the server asks for nothing.
  `client::ServerFlight::client_flight_len` is an upper bound for a
  client with a credential; `Established::written_len` is the length
  written.
- `Credential` and `SigningKey` are exported from the crate root as
  well as from `server`: a certificate chain and its key are not a
  server's alone.
- `client::Connection::set_max_send_fragment` and
  `server::Connection::set_max_send_fragment`: a cap, from 512 to 16384
  bytes, on the content of every record the connection protects from
  the call on, handshake records and application data alike, as
  OpenSSL's `SSL_set_max_send_fragment` and Node's `setMaxSendFragment`
  set; the peer's `record_size_limit` lowers it further. A value outside
  that range is refused with `Error::InvalidConfig`. Without a call the
  cap is 16384 and the bytes sent are as before.
- `server::Connection::peer_signature_algorithms` and
  `keep_peer_signature_algorithms`: the code points of the client's
  `signature_algorithms`, in its order and including ones that have no
  `SignatureScheme`, once the server answered the `ClientHello`, kept in
  a store the caller gives before the handshake; as many as the store
  holds are kept, while the scheme is still chosen from the whole list.
- `server::ClientCheck::with_certificate_authorities` and
  `certificate_authorities`: the DER-encoded names a server's
  `CertificateRequest` lists in `certificate_authorities` (RFC 8446
  §4.2.4), sent as given; none by default, which sends no extension and
  leaves the request's bytes as before. A name that is empty, or names
  that with the signature schemes would not fit the request's 65535-byte
  extension block, are refused with `Error::InvalidConfig`, which
  `with_signature_schemes` now also returns for schemes that no longer
  fit beside the names.
- `server::Credential` (`new`, `with_signing_schemes`, `chain`, `key`,
  `signing_schemes`): a certificate chain, the key of its end-entity
  certificate and the schemes the server signs its `CertificateVerify`
  with, most preferred first, `SignatureScheme::DEFAULT` unless set.
  `server::ServerConfig::from_credentials` makes a configuration of
  several credentials, and `credentials` lists them; the server
  authenticates with the first credential that has a scheme its key
  signs with and the client lists, signs with the first such scheme of
  that credential, and refuses the client with `handshake_failure` when
  none has one. `server::Connection::credential_index` tells which
  credential was chosen. A configuration made with `ServerConfig::new`
  holds one credential and chooses as before.
- `Error::HandshakeMessageTooLarge`: a handshake message from the peer
  longer than the receive buffer takes.
- `Rejection` (`with_alert`, `alert`, `certificate_error`, `From`
  conversions from `torajs_x509::Error` and into `Error`): why a
  certificate verifier refuses the peer's chain.
- `Error::CertificateRejected`: a verifier refused the chain and named
  the alert, which the connection sends.
- Client certificate authentication on the server.
  `server::Connection::with_client_check` makes a connection that sends
  a `CertificateRequest` and checks the client's `Certificate` and
  `CertificateVerify` with a `server::ClientCheck` (`required`,
  `optional`, `with_signature_schemes`, `with_min_rsa_bits` and their
  getters) and a `server::ClientCertVerifier`, implemented by
  `torajs_x509::Verifier`; `server::Connection::peer_signature_scheme`
  tells whether the client authenticated. `server::Connection` takes a
  type parameter `A: server::ClientAuth` (sealed) that defaults to
  `server::NoClientAuth`, which `Connection::new` makes, so existing
  code is unchanged. `Error::CertificateRequired` for a client that
  sends no certificate where one is required.
- `server`: the server's side of a connection. `server::SigningKey`
  (`from_pkcs8_der`, `schemes`), `server::ServerConfig` (`new`,
  `with_alpn`, `with_cipher_suites`, `with_groups` and their getters),
  `server::Connection` (`new`, `recv_buf`, `recv_ack`, `read_plain`,
  `read_ack`, `write_plain`, `encrypt_in_place`, `send_buf`,
  `send_ack`, `key_update`, `close`, `is_handshaking`, `peer_closed`,
  `is_closing`, `error`, `cipher_suite`, `key_exchange_group`,
  `hello_retried`, `signature_scheme`, `alpn`, `server_name`,
  `peer_record_size_limit`, `export_keying_material`),
  `server::RECOMMENDED_BUFFER_LEN`, and `server::KeyUpdateRequest`, the
  client's type re-exported.
- `Error::HandshakeFailure`, `Error::NoApplicationProtocol` and
  `Error::SigningFailed`, the server's refusals, and
  `Error::InappropriateFallback`: a `ClientHello` that does not offer
  TLS 1.3 and carries `TLS_FALLBACK_SCSV` (RFC 7507 §3).
- The `serve` example: an HTTPS server over std sockets.

- `NamedGroup::Secp384r1`: P-384 key exchange, offered after X25519 and
  P-256 in `NamedGroup::DEFAULT`, so a server that prefers it asks for
  a share with a `HelloRetryRequest`.
- `client::ClientConfig::with_groups` and `groups`: the groups offered
  in `supported_groups`, most preferred first; the first `ClientHello`
  carries a key share in the first one.
- `client::Connection::peer_signature_scheme` and
  `client::Established::signature_scheme`: the scheme of the server's
  `CertificateVerify`.
- `TryFrom<u16>` for `CipherSuite`, `NamedGroup` and `SignatureScheme`,
  failing with `Error::IllegalParameter` for a code point the crate does
  not implement.
- `Error::source` returns the `torajs_x509::Error` held by
  `Error::Certificate`.
- `client::Connection::export_keying_material`: the exporter of
  RFC 8446 §7.5, from the end of the handshake on. The connection keeps
  the exporter master secret for it, wiped on drop.
- The `ServerCertVerifier` documentation shows how to keep the
  server's certificate past the handshake with `torajs_x509::Cert::der`.
- `torajs_crypto` re-exported as `torajs_tls::torajs_crypto`, since its
  types (`CpuFeatures`, `EntropySource`, the hashes) appear in this
  crate's API.
- `codec`: `Reader` (`new`, `remaining`, `is_empty`, `finish`,
  `read_bytes`, `read_array`, `read_u8`, `read_u16`, `read_u24`,
  `read_u8_prefixed`, `read_u16_prefixed`, `read_u24_prefixed`) and
  `Writer` (`new`, `len`, `is_empty`, `written`, `put_bytes`, `put_u8`,
  `put_u16`, `put_u24`, `put_u8_prefixed`, `put_u16_prefixed`,
  `put_u24_prefixed`).
- `record`: `HEADER_LEN`, `MAX_PLAINTEXT_LEN`, `MAX_CIPHERTEXT_LEN`,
  `MIN_BUFFER_LEN` (also at the crate root); `ContentType`
  (non-exhaustive, `TryFrom<u8>`, `From<ContentType> for u8`);
  `RecordHeader` (`new`, `with_legacy_version`, `parse`,
  `check_plaintext`, `encode`, `content_type`, `legacy_version`,
  `fragment_len`, `record_len`); `RecordCipher` (`aes_128_gcm`,
  `aes_256_gcm`, `chacha20_poly1305`, `sequence_number`, `seal`, `open`);
  `Opened` (`content_type`, `range`).
- `key_schedule`: `HashAlgorithm` (sealed; `Sha256`, `Sha384`),
  `MAX_HASH_LEN`, `EarlySecret` (`new`, `as_bytes`,
  `into_handshake_secret`), `HandshakeSecret` (`as_bytes`,
  `client_handshake_traffic_secret`, `server_handshake_traffic_secret`,
  `into_master_secret`), `MasterSecret` (`as_bytes`,
  `client_application_traffic_secret`,
  `server_application_traffic_secret`, `exporter_master_secret`,
  `resumption_master_secret`), `HandshakeTrafficSecret` (`as_bytes`,
  `traffic_key`, `finished_key`), `ApplicationTrafficSecret` (the same,
  and `next`, which consumes the current generation),
  `Suite` (`AES_128_GCM_SHA256` and `CHACHA20_POLY1305_SHA256` for
  SHA-256, `AES_256_GCM_SHA384` for SHA-384, `from_cipher_suite`,
  `cipher_suite`, `aead`; `traffic_key` takes one, so a suite of the
  other hash does not compile), `TrafficKey` (`algorithm`, `key`, `iv`,
  `record_cipher`), `FinishedKey` (`as_bytes`, `verify_data`, `verify`)
  and `Secret` (`as_bytes`).
- `client`: `ClientConfig` (`new`, `Default`, `Copy`, `Eq`, `Hash`,
  `with_server_name`, `with_alpn`, `with_cipher_suites`,
  `with_signature_schemes`, `with_middlebox_compatibility` and their
  getters), `DnsName` (`new`, `TryFrom<&str>`, `as_str`, `AsRef<str>`,
  `Copy`, `Display`; `Eq` and `Hash` ignore ASCII case) and
  `ClientHello` (`new`, `config`, `random`, `legacy_session_id`,
  `x25519_public_key`, `encode`, `encode_record`, `retry`, which checks
  a `HelloRetryRequest` and writes the second `ClientHello`, and
  `agree`, which checks a `ServerHello` and computes the shared secret).
- `client`: `ServerHelloMessage` (`parse`; `ServerHello` and
  `HelloRetryRequest` variants), `ServerHello` (`random`,
  `legacy_session_id_echo`, `cipher_suite`, `key_share`),
  `HelloRetryRequest` (`legacy_session_id_echo`, `cipher_suite`,
  `selected_group`, `cookie`), `KeyShare` (`group`, `key_exchange`) and
  `SharedSecret` (`as_bytes`, a `&[u8]` of the group's length; wiped on drop).
- `key_schedule::Transcript` (`new`, `Default`, `Clone`, `after_retry`,
  `update`, `hash`).
- `NamedGroup` (non-exhaustive: `Secp256r1`, `X25519`) and
  `SignatureScheme` (non-exhaustive: ECDSA P-256 / P-384, RSA-PSS and
  PKCS #1 v1.5 with SHA-256, SHA-384 and SHA-512), each with `DEFAULT`,
  `code`, `from_code`, `From<_> for u16` and `Display` with the IANA
  names.
- `CipherSuite` (non-exhaustive: `Aes128GcmSha256`, `Aes256GcmSha384`,
  `ChaCha20Poly1305Sha256`; `DEFAULT`, `code`, `from_code`, `aead`,
  `hash_len`, `From<CipherSuite> for u16`, `Display` with the IANA
  names).
- `record::AeadAlgorithm` (non-exhaustive, `key_len`).
- `Alert` (`LEN`, `new`, `fatal`, `parse`, `encode`, `level`,
  `description`), `AlertLevel` and `AlertDescription` (non-exhaustive,
  conversions from and to `u8`, `Display` with the RFC 8446 names; codes
  RFC 8446 does not name are held by `UnknownLevel` / `UnknownDescription`,
  which only the `u8` conversion makes, so equality is equality of codes
  and the named variants work as `match` patterns). A code a later
  release gives a name to converts to that named variant instead of
  `Unknown`, so the result of `From<u8>` for that code changes in a
  minor release; code that matches on `Unknown` for a specific code
  should compare the `u8` value instead.
- `Error` (non-exhaustive: `DecodeError`, `UnexpectedContentType`,
  `RecordOverflow`, `BadRecordMac`, `MissingContentType`,
  `EmptyFragment`, `BadChangeCipherSpec`, `SequenceExhausted`,
  `BadFinished`, `MessageTooLong`, `BufferTooSmall`,
  `InvalidServerName`, `InvalidConfig`, `EntropyFailed`,
  `UnexpectedMessage`, `IllegalParameter`, `UnsupportedExtension`,
  `MissingExtension`, `ProtocolVersion`, `Downgrade`) and
  `Error::alert`.
- `client::ServerCheck` (`new`, `with_server_name`, `verifier`,
  `server_name`, `now`; `Copy`, `Eq` and `Hash` when the verifier is):
  how the server's chain is checked, by which `ServerCertVerifier`, at
  what time and for which name. The name must be given when no
  `server_name` is sent, and otherwise may only repeat that name.
- `client::ServerFlight` (`new`, made with a `ServerCheck`;
  `server_traffic_key`,
  `client_traffic_key`, `read`, `client_flight_len`, `finish`),
  `client::Progress` (`More`, `Complete`), `client::Established`
  (`written_len`, `alpn`, `record_size_limit`,
  `client_application_traffic_secret`,
  `server_application_traffic_secret`, `exporter_master_secret`,
  `resumption_master_secret`, `into_traffic_secrets`),
  `client::ServerCertVerifier` (implemented for `torajs_x509::Verifier`
  and for references), `client::MAX_INTERMEDIATES`, and
  `codec::split_handshake_message`.
- `ClientConfig::with_min_rsa_bits` and `min_rsa_bits` (1024 by
  default; a lower floor is taken as 1024). End-entity RSA keys over
  4096 bits are refused with `unsupported_certificate`.
- A `CertificateRequest` during the handshake must have an empty
  `certificate_request_context` (`decode_error` otherwise) and is
  answered with an empty `Certificate`, `0b 00 00 04 00 00 00 00`;
  post-handshake authentication is not offered.
- The `ClientHello` offers `record_size_limit` (RFC 8449) with
  2^14 + 1; a `ServerHello` carrying it is refused with
  `illegal_parameter`.
- `Error::Certificate`, `Error::UnsupportedCertificate`,
  `Error::BadSignature` and `Error::HashMismatch`.
- `client::Connection`: a client connection over a receive buffer and
  a send buffer the caller lends it (`new`, from a `ClientHello`, a
  `ServerCheck`, the `CpuFeatures` and the buffers; `from_flight`,
  generic over the hash, `recv_buf`, `recv_ack`, `read_plain`,
  `read_ack`, `write_plain`, `encrypt_in_place`, `send_buf`,
  `send_ack`, `key_update`, which takes a
  `client::KeyUpdateRequest` (`NotRequested`, `Requested`), `close`, `is_handshaking`, `peer_closed`,
  `is_closing`, `error`, `cipher_suite`, `alpn`): the handshake with the
  dummy `change_cipher_spec` of the compatibility mode, application data
  in records cut to the server's `record_size_limit` with no padding,
  `NewSessionTicket` checked and dropped, `KeyUpdate` both ways and
  before the record limits of RFC 8446 §5.5, `close_notify` both ways,
  alerts, and the refusal of a `CertificateRequest` after the
  handshake; `client::RECOMMENDED_BUFFER_LEN`, the size of receive
  buffer it is meant to get.
- `Error::PeerAlert` and `Error::InvalidCall`.
- Dependencies on `torajs-crypto` and `torajs-x509`, re-exported as
  `torajs_tls::torajs_x509`. Types of `torajs-x509` are part of this
  crate's public API, so a `torajs-x509` release that breaks
  compatibility brings a `torajs-tls` release that breaks it too: a new
  major version (a new minor version while below 1.0).
- `Display` for `AlertLevel` (`warning`, `fatal`, `unknown(<code>)`),
  `record::ContentType` (`change_cipher_spec`, `alert`, `handshake`,
  `application_data`) and `Alert` (`<level> <description>`, as in
  `fatal bad_record_mac`).
- `client::Connection::key_exchange_group`, `hello_retried` and
  `peer_record_size_limit`: the group of the server's key share, whether
  a `HelloRetryRequest` came first, and the server's
  `record_size_limit`, which the handshake settles and the caller could
  otherwise learn only by parsing the handshake records again.
- A cargo feature `tls12`, off by default, that builds a TLS 1.2 client
  beside TLS 1.3, starting with the TLS 1.2 pseudorandom function (RFC
  5246 §5), checked against the vectors of the IETF TLS mailing list
  and NIST's SP 800-135 TLS vectors; the extended master secret (RFC
  7627 §4), the key block (RFC 5246 §6.3) and the `Finished`
  `verify_data` (RFC 5246 §7.4.9); and TLS 1.2 record protection with
  AES-GCM (RFC 5288) and ChaCha20-Poly1305 (RFC 7905). Without the
  feature no TLS 1.2 code
  is built.
- `ProtocolVersion` (`Tls12`, `Tls13`) and `CipherSuite::version`; every
  suite of a build without the `tls12` feature is TLS 1.3. With the
  feature, the six TLS 1.2 ECDHE AEAD suites
  (`EcdheEcdsaAes128GcmSha256`, `EcdheRsaAes128GcmSha256`,
  `EcdheEcdsaChaCha20Poly1305Sha256`, `EcdheRsaChaCha20Poly1305Sha256`,
  `EcdheEcdsaAes256GcmSha384`, `EcdheRsaAes256GcmSha384`) and
  `CipherSuite::DEFAULT_TLS12`. `ClientConfig::with_cipher_suites` and
  `ServerConfig::with_cipher_suites` refuse a TLS 1.2 suite with
  `Error::InvalidConfig`, `key_schedule::Suite::from_cipher_suite` gives
  `None` for one, and `ServerHelloMessage::parse` refuses a TLS 1.3
  `ServerHello` or `HelloRetryRequest` naming one with
  `Error::IllegalParameter`.
- `Error::ExtendedMasterSecretRequired` and `Error::BadRenegotiationInfo`
  (both `handshake_failure`), for a TLS 1.2 `ServerHello` without
  `extended_master_secret` and one whose `renegotiation_info` is not
  empty. RFC 7627 §5.2 says a client SHOULD abort without the extended
  master secret; the crate always does, as a policy. The TLS 1.2
  `ServerHello` reader behind the `tls12` feature checks the downgrade
  sentinel before `legacy_version`, refuses an echo of the client's
  session id, a suite or compression method not offered, extensions
  that belong to TLS 1.3 or were never offered, and keeps no session id.
  Its TLS 1.2 `Certificate` reader takes a key that fits the suite (RSA
  for ECDHE_RSA, P-256 or P-384 for ECDHE_ECDSA, on a curve the client
  offered, RFC 8422 §5.3) and checks the chain as TLS 1.3 does; a
  `CertificateRequest` is checked and answered with an empty
  `Certificate`. The `ServerKeyExchange` reader takes a named curve the client
  offered and verifies the signature before the key is used, with any of
  the eight signature schemes the client can offer: ECDSA with SHA-256
  or SHA-384 on either curve, RSA-PSS and PKCS #1 v1.5 with SHA-256,
  SHA-384 or SHA-512. The TLS 1.2 handshake state machine takes the server's
  messages in order, ignores a `HelloRequest` during the handshake
  without hashing it (32 at most), and writes the client's flight
  (`ClientKeyExchange`, `ChangeCipherSpec`, `Finished`) in one piece.
- With the `tls12` feature, `ClientConfig::with_min_version` and
  `min_version`, `ClientConfig::with_tls12_cipher_suites` and
  `tls12_cipher_suites`: a client configured with
  `ProtocolVersion::Tls12` offers the TLS 1.2 suites after the TLS 1.3
  ones, TLS 1.2 in `supported_versions`, and `renegotiation_info`,
  `extended_master_secret` and `ec_point_formats` after ALPN, and its
  `Connection` completes a TLS 1.2 handshake with a server that answers
  without `supported_versions`. The default stays TLS 1.3, whose
  `ClientHello` and behavior are unchanged with the feature on. On a TLS
  1.2 connection `key_update` and `export_keying_material` return
  `Error::InvalidCall`, and an AES-GCM key at its record limit makes the
  client send `close_notify`, after which `write_plain` returns
  `Error::SequenceExhausted`. Once a TLS 1.2 `ServerHello` is taken,
  every record must carry version 0x0303 (`Error::ProtocolVersion`).
- `client::Connection::protocol_version`: the version the server chose,
  once its `ServerHello` is read.
- `AlertDescription::NoRenegotiation` (100, RFC 5246 §7.2.2). A TLS 1.2
  client connection answers a `HelloRequest` after the handshake with a
  warning `no_renegotiation` and goes on, never renegotiating, and
  answers the server's `close_notify` with its own at once, since TLS
  1.2 has no half-closed connection (RFC 5246 §7.2.1).

### Changed

- `client::SharedSecret::as_bytes` (breaking) returns `&[u8]` instead of
  `&[u8; 32]`: a P-384 secret is 48 bytes. It is still a `const fn`.
- `client::Connection` answers a `ServerHello` that follows a
  `HelloRetryRequest` without TLS 1.3 in `supported_versions` with
  `illegal_parameter` (RFC 8446 §4.1.4: the server changed the version
  the request selected) instead of `protocol_version`.
  `ServerHelloMessage::parse` still returns `Error::ProtocolVersion` or
  `Error::Downgrade` there: it parses one message and does not know
  whether a `HelloRetryRequest` came first.
- `record::RecordCipher::open` no longer advances the sequence number
  when a record authenticates but its decrypted content is refused.
  Such an error closes the cipher either way, so only
  `sequence_number` shows the difference.
- `key_schedule` (breaking): `TrafficSecret` is split into
  `HandshakeTrafficSecret` and `ApplicationTrafficSecret`, and only the
  latter has `next`, so deriving a further generation of a handshake
  traffic secret no longer compiles. The two handshake methods of
  `HandshakeSecret` return `HandshakeTrafficSecret`; the two application
  methods of `MasterSecret` and of `client::Established`, and
  `Established::into_traffic_secrets`, return `ApplicationTrafficSecret`.
- `client::Connection` (breaking): `from_sha256_flight` and
  `from_sha384_flight` are replaced by one `from_flight`, generic over
  the `HashAlgorithm` of the `ServerFlight`, so code generic over the
  hash can hand its flight over.

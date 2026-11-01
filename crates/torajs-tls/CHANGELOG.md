# Changelog

All notable changes to `torajs-tls` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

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
  `resumption_master_secret`), `TrafficSecret` (`as_bytes`, `next`,
  `traffic_key`, `finished_key`), `TrafficKey` (`algorithm`, `key`, `iv`,
  `record_cipher`), `FinishedKey` (`as_bytes`, `verify_data`, `verify`)
  and `Secret` (`as_bytes`).
- `record::AeadAlgorithm` (non-exhaustive, `key_len`).
- `Alert` (`LEN`, `new`, `fatal`, `parse`, `encode`, `level`,
  `description`), `AlertLevel` and `AlertDescription` (non-exhaustive,
  conversions from and to `u8`, `Display` with the RFC 8446 names; codes
  RFC 8446 does not name are held by `UnknownLevel` / `UnknownDescription`,
  which only the `u8` conversion makes, so equality is equality of codes
  and the named variants work as `match` patterns).
- `Error` (non-exhaustive: `DecodeError`, `UnexpectedContentType`,
  `RecordOverflow`, `BadRecordMac`, `MissingContentType`,
  `EmptyFragment`, `BadChangeCipherSpec`, `SequenceExhausted`,
  `BadFinished`, `MessageTooLong`, `BufferTooSmall`) and
  `Error::alert`.
- Dependency on `torajs-crypto`.

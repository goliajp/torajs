# torajs-tls

TLS 1.3 ([RFC 8446](https://www.rfc-editor.org/rfc/rfc8446)) for
`no_std` Rust, without I/O, without an allocator and without unsafe code;
with the `tls12` feature, a TLS 1.2
([RFC 5246](https://www.rfc-editor.org/rfc/rfc5246)) client as well.
The crate reads and writes bytes in buffers the caller owns; moving those
bytes over a socket, a pipe or an event loop is the caller's job. The
dependencies are `torajs-crypto`, which provides the AEAD ciphers, key
exchange and hashes, and `torajs-x509`, which parses certificates,
verifies signatures and builds certification paths.

This release holds the client's side of a connection, `client::Connection`,
the server's side, `server::Connection`, and the layers they are built
from:

- `codec`: the presentation language of RFC 8446 §3 on the wire.
  `Reader` reads `uint8`, `uint16`, `uint24`, fixed-length fields and
  vectors with a one-, two- or three-byte length prefix out of a borrowed
  input, without copying. `Writer` writes them into a caller's buffer and
  fills in a vector's length prefix after its content. A failed read or
  write leaves the cursor where it was.
- `record`: record headers (`RecordHeader`), the length limits of §5.1
  and §5.2, and `RecordCipher`, which protects and opens records in place
  under one traffic key with AES-128-GCM, AES-256-GCM or
  ChaCha20-Poly1305 (§5.2–§5.4).
- `key_schedule`: the key schedule of §7.1 over SHA-256 or SHA-384, one
  type per stage (`EarlySecret` → `HandshakeSecret` → `MasterSecret`),
  traffic secrets and the record key and IV derived from them (§7.3)
  for a `Suite` whose hash is the schedule's, so an AEAD cannot be paired
  with the wrong hash,
  `Finished` keys and `verify_data` (§4.4.4), the next generation of
  an application traffic secret after a `KeyUpdate` (§7.2), and
  `Transcript`, the running transcript hash, with the synthetic
  `message_hash` that stands for the first `ClientHello` after a
  `HelloRetryRequest` (§4.4.1).
- `client`: `ClientConfig` (server name, ALPN protocols, cipher suites,
  key exchange groups, signature schemes, middlebox compatibility mode),
  `DnsName` (a host name checked for `server_name`) and `ClientHello`,
  which draws the `Random`, the `legacy_session_id`, an X25519 key and
  the seed of the P-256 and P-384 keys from the caller's entropy source
  and writes the message, or the record that carries it, into the
  caller's buffer (§4.1.2). It offers TLS 1.3 (and TLS 1.2 when
  configured so, see [TLS 1.2](#tls-12)), the configured
  groups (by default X25519, P-256 and P-384) with a key share in the
  first, and no pre-shared key. `ClientHello::with_credential` makes the
  same message for a client that has a certificate to show (see
  [Client certificates](#client-certificates)). `ServerHelloMessage` parses the server's
  reply, a `ServerHello` or a `HelloRetryRequest` (§4.1.3, §4.1.4);
  `ClientHello::retry` checks a `HelloRetryRequest` and writes the second
  `ClientHello`, and `ClientHello::agree` checks a `ServerHello` and
  computes the X25519, P-256 or P-384 `SharedSecret` the handshake secret is
  extracted from. The `ClientHello` also offers `record_size_limit`
  (RFC 8449) with 2^14 + 1, so a server may ask for smaller records.
- `client::ServerFlight`: the rest of the client's handshake. Made from
  the `ClientHello`, the `ServerHello`, the transcript so far and a
  `client::ServerCheck`: a `ServerCertVerifier` (implemented by
  `torajs_x509::Verifier`; a refusal is a `Rejection`, made from an
  X.509 error or naming an alert of the verifier's own), the current time and, when no `server_name`
  is sent, the name to check the certificate for (normally the server's
  IP address; with a `server_name` sent, the certificate is checked for
  that name, and a name given as well must be the same). It gives the handshake traffic
  keys, reads the server's `EncryptedExtensions`, optional
  `CertificateRequest`, `Certificate`, `CertificateVerify` and
  `Finished` in order (§4.3, §4.4), and writes the client's answer: when
  a certificate was requested, an empty `Certificate` (the eight bytes
  `0b 00 00 04 00 00 00 00`) or, from a client with a credential, its
  chain and a `CertificateVerify`; then its `Finished`. The
  result, `Established`, holds the application traffic secrets, the
  exporter and resumption master secrets, the ALPN protocol and the
  server's record size limit. `codec::split_handshake_message` cuts
  decrypted record content into messages.
- `client::Connection`: a whole client connection over two buffers the
  caller lends it, a receive buffer and a send buffer of at least
  `MIN_BUFFER_LEN` bytes each (the receive buffer best of
  `client::RECOMMENDED_BUFFER_LEN`), in the manner of BearSSL's engine:
  `recv_buf` / `recv_ack` take bytes from the network, `read_plain` /
  `read_ack` hand application data to the caller where it was decrypted,
  `write_plain` / `encrypt_in_place` let the caller write application
  data straight into the send buffer and protect it there, and
  `send_buf` / `send_ack` hand records to the network. Made from the
  `ClientHello`, a `ServerCheck`, the `CpuFeatures` and the two
  buffers, it drives the
  handshake from the `ClientHello` (or, with `from_flight`, from a
  `ServerFlight` the caller reached
  itself), sends the dummy `change_cipher_spec` of the middlebox
  compatibility mode before its second flight and drops the server's
  (§D.4), then carries application data, `KeyUpdate` (`key_update`, and
  answers to the server's) and `close_notify` (`close`), and exports
  keying material (`export_keying_material`, §7.5).
- `server`: `SigningKey`, the private key of the server's end-entity
  certificate read from unencrypted PKCS #8 (ECDSA on P-256 or P-384, or
  RSA of 2048 to 4096 bits, which signs with RSASSA-PSS), `Credential`
  (a certificate chain, the key, which must be the end-entity
  certificate's and allowed `digitalSignature` by its key usage, and
  the schemes it signs with, most preferred first), `ServerConfig` (one
  credential or more, most preferred first, and the cipher suites,
  groups and ALPN protocols the server accepts), and
  `server::Connection`, which works over two caller buffers as the
  client does. It reads the `ClientHello` and enforces the rules of
  §4.1.2, §4.2 and §9.2 on it (one that does not offer TLS 1.3 is a
  `protocol_version`, or an `inappropriate_fallback` when it carries
  `TLS_FALLBACK_SCSV`, RFC 7507 §3), chooses its most preferred suite,
  group with a key share and ALPN protocol the client offers and the
  first of its credentials with a signing scheme the client accepts,
  signing with that credential's most preferred such scheme
  (`credential_index` tells which), asks for
  a key share with a `HelloRetryRequest` when the client sent none in a
  group it accepts (§4.1.4), writes the `ServerHello` and the protected
  `EncryptedExtensions` (with `supported_groups` listing all its groups
  when the group agreed on is not its first, §4.2.7), `Certificate`,
  `CertificateVerify` and
  `Finished` (within the client's `record_size_limit`), checks the
  client's `Finished`, then carries application data, `KeyUpdate` and
  `close_notify`. The server's random values come from a seed drawn
  from the caller's entropy source when the connection is made. Made
  with `Connection::with_client_check` instead of `Connection::new`, it
  also sends a `CertificateRequest` and checks the client's
  `Certificate` and `CertificateVerify` with a `ClientCheck`: a
  `ClientCertVerifier` (implemented by `torajs_x509::Verifier` for the
  `id-kp-clientAuth` purpose), the current time, whether a certificate
  is required or optional, the signature schemes requested and the RSA
  floor; `peer_signature_scheme` tells whether the client authenticated.
- `CipherSuite`, `NamedGroup` and `SignatureScheme`: the cipher suites
  (§B.4), key exchange groups (§4.2.7) and signature schemes (§4.2.3)
  this crate implements, and their code points.
- `Alert`, `AlertLevel` and `AlertDescription`: alert messages (§6).
- `Error`: why an operation failed; `Error::alert` gives the alert to
  send to the peer for it.

## Usage

```rust
use torajs_crypto::cpu::CpuFeatures;
use torajs_tls::record::{ContentType, HEADER_LEN, RecordCipher, RecordHeader};
use torajs_tls::{Alert, Error, MIN_BUFFER_LEN};

/// Opens the next protected record at the front of `incoming`.
/// Returns how many bytes it took, or `None` when the record is not
/// complete yet.
fn read_record(rx: &mut RecordCipher, incoming: &mut [u8]) -> Result<Option<usize>, Error> {
    let Some(head) = incoming.first_chunk() else {
        return Ok(None);
    };
    let header = RecordHeader::parse(head)?;
    if incoming.len() < header.record_len() {
        return Ok(None);
    }
    let opened = rx.open(&mut incoming[..header.record_len()])?;
    let content = &incoming[opened.range()];
    if opened.content_type() == ContentType::Alert {
        let _alert = Alert::parse(content)?;
    }
    Ok(Some(header.record_len()))
}

fn main() -> Result<(), Error> {
    let cpu = CpuFeatures::compile_time();
    let mut tx = RecordCipher::chacha20_poly1305(&[1; 32], &[2; 12], cpu);
    let mut rx = RecordCipher::chacha20_poly1305(&[1; 32], &[2; 12], cpu);

    // the content goes after the room left for the header
    let mut buf = [0u8; MIN_BUFFER_LEN];
    buf[HEADER_LEN..HEADER_LEN + 4].copy_from_slice(b"ping");
    let len = tx.seal(ContentType::ApplicationData, &mut buf, 4, 0)?;
    assert_eq!(read_record(&mut rx, &mut buf[..len])?, Some(len));
    Ok(())
}
```

A buffer of `MIN_BUFFER_LEN` (5 + 2^14 + 256) bytes holds any record a
conforming peer may send.

A server that lets in only clients with a certificate from its own
roots makes its connection with `with_client_check`; moving the bytes is
the caller's, here through two closures:

```rust
use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::rand::EntropySource;
use torajs_tls::server::{ClientCheck, Connection, RECOMMENDED_BUFFER_LEN, ServerConfig, SigningKey};
use torajs_tls::torajs_x509::{TrustAnchor, UnixTime, Verifier};
use torajs_tls::{Error, SignatureScheme};

/// Runs the handshake of a server that requires a client certificate
/// chaining to one of `client_roots`, and returns the scheme the client
/// signed its `CertificateVerify` with, or `None` when the client went
/// away first. `send` takes bytes for the client; `receive` writes bytes
/// from it into its argument and returns how many.
fn handshake(
    chain: &[&[u8]],
    key: &SigningKey,
    client_roots: &[TrustAnchor<'_>],
    now: UnixTime,
    os: &mut impl EntropySource,
    mut send: impl FnMut(&[u8]),
    mut receive: impl FnMut(&mut [u8]) -> usize,
) -> Result<Option<SignatureScheme>, Error> {
    let config = ServerConfig::new(chain, key)?;
    let check = ClientCheck::required(Verifier::new(client_roots), now);
    let mut recv = [0u8; RECOMMENDED_BUFFER_LEN];
    let mut out = [0u8; RECOMMENDED_BUFFER_LEN];
    let cpu = CpuFeatures::compile_time();
    let mut conn = Connection::with_client_check(config, check, os, cpu, &mut recv, &mut out)?;
    while conn.is_handshaking() {
        let pending = conn.send_buf().len();
        send(conn.send_buf());
        conn.send_ack(pending)?;
        let n = receive(conn.recv_buf());
        if n == 0 {
            return Ok(None);
        }
        if let Err(e) = conn.recv_ack(n) {
            // the alert for the error waits in send_buf
            send(conn.send_buf());
            return Err(e);
        }
    }
    Ok(conn.peer_signature_scheme())
}
```

## Record layer

| rule | RFC 8446 | error (alert) |
|---|---|---|
| unknown record content type | §5 | `UnexpectedContentType` (`unexpected_message`) |
| fragment over 2^14 + 256 bytes | §5.2 | `RecordOverflow` (`record_overflow`) |
| unprotected fragment over 2^14 bytes | §5.1 | `RecordOverflow` (`record_overflow`) |
| decrypted `TLSInnerPlaintext` over 2^14 + 1 bytes | §5.4 | `RecordOverflow` (`record_overflow`) |
| `legacy_record_version` | §5.1 | not checked, but authenticated as part of the header |
| outer type of a protected record other than `application_data` | §5.2 | `UnexpectedContentType` (`unexpected_message`) |
| authentication failure, or a fragment shorter than a tag | §5.2 | `BadRecordMac` (`bad_record_mac`) |
| decrypted record with no non-zero byte | §5.4 | `MissingContentType` (`unexpected_message`) |
| inner type other than `alert`, `handshake` or `application_data` | §5 | `UnexpectedContentType` (`unexpected_message`) |
| empty handshake or alert fragment | §5.1 | `EmptyFragment` (`unexpected_message`) |
| unprotected `change_cipher_spec` fragment not exactly one byte long | §5 | `BadChangeCipherSpec` (`unexpected_message`) |
| sequence number reaching 2^64 - 1 | §5.3 | `SequenceExhausted` (close without an alert) |

`RecordCipher::seal` holds the caller to the same content-type rules:
it refuses `change_cipher_spec`, which is never protected, and empty
content of any type but application data, and writes nothing then.

The per-record nonce is the IV XORed with the 64-bit sequence number,
left-padded with zeros (§5.3); the additional data is the 5-byte record
header (§5.2). The sequence number moves on only when a record is sealed
or opened successfully. Once `open` rejects a record's fragment (shorter
than a tag, failing authentication, or decrypting to no content type, an
inner type other than the three allowed, or an empty handshake or alert)
the `RecordCipher` stays closed and every later `open` returns
`BadRecordMac` without decrypting, since the connection has to end. An
incomplete record (`DecodeError`), a wrong outer type and an oversized
fragment leave it open; the caller still has to close the connection
after any error but an incomplete record. Padding is
stripped by scanning from the end, so the time `open` takes depends on
the padding length, as §5.4 allows.

## Server authentication

| rule | RFC | error (alert) |
|---|---|---|
| `EncryptedExtensions` with an extension not offered | 8446 §4.2 | `UnsupportedExtension` (`unsupported_extension`) |
| an extension defined for other messages, or listed twice (in `EncryptedExtensions`) | 8446 §4.2 | `IllegalParameter` (`illegal_parameter`) |
| `server_name` answer that is not empty | 6066 §3 | `DecodeError` (`decode_error`) |
| ALPN answer not exactly one offered protocol | 7301 §3.1 | `IllegalParameter` (`illegal_parameter`) |
| `record_size_limit` below 64 (above 2^14 + 1 is taken as 2^14 + 1) | 8449 §4 | `IllegalParameter` (`illegal_parameter`) |
| non-empty `certificate_request_context` in a `CertificateRequest` during the handshake | 8446 §4.3.2 | `DecodeError` (`decode_error`) |
| `CertificateRequest` without `signature_algorithms` | 8446 §4.3.2 | `MissingExtension` (`missing_extension`) |
| `CertificateRequest` extension listed twice | 8446 §4.2, §6.2 | `DecodeError` (`decode_error`) |
| `CertificateRequest` whose `signature_algorithms` holds no scheme the client's credential signs with | 8446 §4.4.2 allows an empty `Certificate` instead; see [Client certificates](#client-certificates) | `HandshakeFailure` (`handshake_failure`) |
| non-empty `certificate_request_context` in the server's `Certificate` | 8446 §4.4.2 | `IllegalParameter` (`illegal_parameter`) |
| empty certificate list, or an empty certificate | 8446 §4.4.2, §4.4.2.4 | `DecodeError` (`decode_error`) |
| extensions in a certificate entry (the client asks for none) | 8446 §4.4.2 | `UnsupportedExtension` (`unsupported_extension`) |
| end-entity key other than ECDSA P-256 / P-384 or RSA, or key usage without `digitalSignature` | 8446 §4.4.2.2, RFC 5280 §4.2.1.3 | `UnsupportedCertificate` (`unsupported_certificate`) |
| end-entity RSA key under the configured floor (1024 bits by default; a lower floor is taken as 1024) | 8446 §4.4.2.2 | `UnsupportedCertificate` (`unsupported_certificate`) |
| end-entity RSA key over 4096 bits, the largest `torajs-crypto` verifies with | 8446 §4.4.2.2 | `UnsupportedCertificate` (`unsupported_certificate`) |
| more than `client::MAX_INTERMEDIATES` (16) certificates after the end-entity one | 8446 §4.4.2 | `UnsupportedCertificate` (`unsupported_certificate`) |
| certificate that does not parse, or a chain the verifier refuses | 8446 §4.4.2.4 | `Certificate(_)` (`certificate_expired`, `unknown_ca`, `unsupported_certificate`, `certificate_unknown` or `bad_certificate`) |
| `CertificateVerify` scheme not offered, PKCS #1 v1.5, or not fitting the key | 8446 §4.2.3, §4.4.3 | `IllegalParameter` (`illegal_parameter`) |
| `CertificateVerify` signature that does not verify | 8446 §4.4.3 | `BadSignature` (`decrypt_error`) |
| wrong `Finished.verify_data` | 8446 §4.4.4 | `BadFinished` (`decrypt_error`) |
| a message out of order, or any message after a refused one | 8446 §4 | `UnexpectedMessage` (`unexpected_message`) |

The `CertificateVerify` signature is checked over 64 spaces, the context
string "TLS 1.3, server CertificateVerify", a zero byte and the
transcript hash, with the DER `AlgorithmIdentifier` this crate builds for
the scheme (ECDSA with SHA-256 or SHA-384; RSASSA-PSS with MGF1 over the
same hash and a salt as long as the hash), by
`torajs_x509::verify_signature`.

## Client authentication

A server connection made with `Connection::with_client_check` sends a
`CertificateRequest` right after `EncryptedExtensions`, with an empty
`certificate_request_context` and `signature_algorithms` listing the
`ClientCheck`'s schemes (`SignatureScheme::DEFAULT` unless set), and
reads the client's `Certificate` and, when the list is not empty, its
`CertificateVerify` before its `Finished`; the three may share records.
A client that sends a certificate the check refuses fails the handshake
whether a certificate is required or optional. A connection made with
`Connection::new` asks for none, and a client `Certificate` sent to it
is an `unexpected_message`.

| rule | RFC | error (alert) |
|---|---|---|
| a message other than `Certificate` where it is expected, or other than `CertificateVerify` after a non-empty one | 8446 §4.4.2, §4.4.3 | `UnexpectedMessage` (`unexpected_message`) |
| non-empty `certificate_request_context` | 8446 §4.4.2 | `IllegalParameter` (`illegal_parameter`) |
| an empty certificate | 8446 §4.4.2 | `DecodeError` (`decode_error`) |
| extensions in a certificate entry (the server asks for none) | 8446 §4.4.2 | `UnsupportedExtension` (`unsupported_extension`) |
| an empty certificate list where a certificate is required | 8446 §4.4.2.4 | `CertificateRequired` (`certificate_required`) |
| end-entity key other than ECDSA P-256 / P-384 or RSA (`rsaEncryption`) of the configured floor to 4096 bits, or key usage without `digitalSignature` (checked before the verifier) | 8446 §4.4.2.2, RFC 5280 §4.2.1.3 | `UnsupportedCertificate` (`unsupported_certificate`) |
| more than `client::MAX_INTERMEDIATES` (16) certificates after the end-entity one | 8446 §4.4.2 | `UnsupportedCertificate` (`unsupported_certificate`) |
| certificate that does not parse, or a chain the verifier refuses with an X.509 error | 8446 §4.4.2.4 | `Certificate(_)` (`certificate_expired`, `unknown_ca`, `unsupported_certificate`, `certificate_unknown` or `bad_certificate`) |
| a chain the verifier refuses with an alert of its own (`Rejection::with_alert`) | 8446 §6.2 | `CertificateRejected(_)` (the alert named) |
| `CertificateVerify` scheme not requested, PKCS #1 v1.5, or not fitting the key | 8446 §4.2.3, §4.4.3 | `IllegalParameter` (`illegal_parameter`) |
| `CertificateVerify` signature that does not verify, over "TLS 1.3, client CertificateVerify" | 8446 §4.4.3 | `BadSignature` (`decrypt_error`) |
| `Finished.verify_data` not over the transcript up to the client's last message before it | 8446 §4.4.4 | `BadFinished` (`decrypt_error`) |

## Connection

Records the client protects carry no padding, hide the content type
inside (§5.2, §5.4) and hold no more content than the server's
`record_size_limit` allows (RFC 8449 §4). A handshake message may span
records, and several may share one; a server handshake message longer
than the receive buffer less one record, or that does not fit together
with the record that brings its rest, ends the connection with
`HandshakeMessageTooLarge` (`illegal_parameter`), the first as soon as
its header comes. A handshake message of a type the handshake does not
take at that point is refused as soon as its header comes, with
`UnexpectedMessage`. A receive buffer of `RECOMMENDED_BUFFER_LEN` (twice
`MIN_BUFFER_LEN`) takes any message of up to 16 646 bytes. While application data waits to be read, the records
received behind it wait too.

| rule | RFC | error (alert) |
|---|---|---|
| a dummy `change_cipher_spec` other than the byte 1 | 8446 §5 | `BadChangeCipherSpec` (`unexpected_message`) |
| a `change_cipher_spec` after the server's `Finished` | 8446 §5 | `UnexpectedContentType` (`unexpected_message`) |
| a 33rd dummy `change_cipher_spec` during the handshake (a resource bound, not an RFC 8446 rule) | — | `UnexpectedMessage` (`unexpected_message`) |
| an unprotected record once keys are in place | 8446 §5.2 | `UnexpectedContentType` (`unexpected_message`) |
| application data before the server's `Finished` | 8446 §2 | `UnexpectedMessage` (`unexpected_message`) |
| another record, a `change_cipher_spec` included, between the parts of a handshake message | 8446 §5.1 | `UnexpectedMessage` (`unexpected_message`) |
| `HelloRetryRequest`, `ServerHello`, the server's `Finished` or `KeyUpdate` not ending its record (checked before the client answers it) | 8446 §5.1 | `UnexpectedMessage` (`unexpected_message`) |
| `NewSessionTicket` with an empty ticket or a malformed `early_data` | 8446 §4.6.1 | `DecodeError` (`decode_error`) |
| `NewSessionTicket` extension listed twice, or one of other messages | 8446 §4.2 | `IllegalParameter` (`illegal_parameter`) |
| `KeyUpdate` of a length other than one byte | 8446 §4.6.3 | `DecodeError` (`decode_error`) |
| `KeyUpdate` with a value other than 0 or 1 | 8446 §4.6.3 | `IllegalParameter` (`illegal_parameter`) |
| `CertificateRequest` after the handshake (no `post_handshake_auth` sent) | 8446 §4.6.2 | `UnexpectedMessage` (`unexpected_message`) |
| any other message after the handshake | 8446 §4 | `UnexpectedMessage` (`unexpected_message`) |
| an alert other than `close_notify` and `user_canceled`, whatever its level; `close_notify` before the handshake completes | 8446 §6 | `PeerAlert(_)` (no alert) |

- A `NewSessionTicket` is checked for form and dropped: this client
  resumes no session. Unknown ticket extensions are ignored (§4.6.1).
- A `KeyUpdate` from the server switches the key it is read under at
  once. When it asks for one in return, the client writes its own into
  `send_buf` as soon as it reads the request, without waiting for
  application data to send, and then switches its key; requests that
  come while that answer still waits for room in the send buffer share
  it, and after `close` it sends none. A `KeyUpdate` of the
  client's not sent yet when the server's arrives asks for nothing, the
  server's key being new already. `key_update` sends one
  on the caller's request, asking for one in return when given
  `KeyUpdateRequest::Requested`.
- Before a key has protected 2^24 records under AES-GCM (§5.5 allows
  2^24.5), or the last sequence number under ChaCha20-Poly1305, the
  client sends a `KeyUpdate` and switches; when the server's key reaches
  the same limit, the client asks it to update.
- After the server's `close_notify` nothing more is read; the client
  writes until `close`, which sends its own `close_notify` (warning
  level). `user_canceled` is taken as the announcement of a
  `close_notify`.
- After any error the connection is over: the alert for the error, if
  any, is written into the send buffer (protected once keys are in
  place), and every later call returns the same error, but for
  `send_buf` and `send_ack`, which hand out the alert, and `recv_buf`
  and `read_plain`, which are empty. Errors of the caller
  (`InvalidCall`) leave the connection as it was.

## TLS 1.2

The `tls12` cargo feature, off by default, adds a TLS 1.2 client. Without
it no TLS 1.2 code is built. With it, a client offers TLS 1.2 only when
its configuration says so; the default stays TLS 1.3 alone, and its
`ClientHello` is the same byte for byte:

```rust
# #[cfg(feature = "tls12")]
# {
use torajs_tls::ProtocolVersion;
use torajs_tls::client::{ClientConfig, DnsName};

let config = ClientConfig::new()
    .with_server_name(DnsName::new("example.com")?)
    .with_min_version(ProtocolVersion::Tls12);
assert_eq!(config.tls12_cipher_suites(), torajs_tls::CipherSuite::DEFAULT_TLS12);
# }
# Ok::<(), torajs_tls::Error>(())
```

Such a `ClientHello` lists the TLS 1.2 suites after the TLS 1.3 ones,
TLS 1.2 after TLS 1.3 in `supported_versions`, and three more
extensions after ALPN: an empty `renegotiation_info` (RFC 5746),
`extended_master_secret` (RFC 7627) and `ec_point_formats` with
`uncompressed` alone (RFC 8422). A server that answers without
`supported_versions` gets the TLS 1.2 handshake, and
`Connection::protocol_version` reports which version was chosen. The
rest of the `Connection` API is the same.

| | TLS 1.2 client |
|---|---|
| key exchange | ECDHE over X25519, P-256 or P-384, the curves of `supported_groups` (RFC 8422) |
| cipher suites | `TLS_ECDHE_{ECDSA,RSA}_WITH_AES_128_GCM_SHA256`, `..._CHACHA20_POLY1305_SHA256`, `..._AES_256_GCM_SHA384` (RFC 5289, RFC 7905) |
| `ServerKeyExchange` signatures | every scheme the client offers: ECDSA with SHA-256 or SHA-384 on either curve, RSA-PSS and PKCS #1 v1.5 with SHA-256, SHA-384 or SHA-512 |
| master secret | the extended master secret only (RFC 7627): a server without `extended_master_secret` is refused with `handshake_failure`. RFC 7627 §5.2 makes that abort a SHOULD; the crate always takes it |
| renegotiation | never: a server without `renegotiation_info` is taken, since the client never renegotiates (RFC 5746 §4.1 leaves that to the client); a `HelloRequest` during the handshake is ignored and kept out of the transcript, one after it is answered with a warning `no_renegotiation` |
| downgrade | the `DOWNGRD` sentinels of RFC 8446 §4.1.3 in `ServerHello.random` are refused |
| session resumption | none: no `session_ticket`, and no session id is kept. `legacy_session_id` stays the 32 random bytes of the TLS 1.3 compatibility mode, drawn anew for each connection |
| after the handshake | no `KeyUpdate`: `key_update` returns `InvalidCall`; at the AES-GCM record limit the client sends `close_notify` and `write_plain` then returns `SequenceExhausted`. The server's `close_notify` is answered at once (RFC 5246 §7.2.1). `export_keying_material` returns `InvalidCall` |

Not offered: RSA key exchange, CBC and other non-AEAD suites, client
certificates (a `CertificateRequest` is answered with an empty
`Certificate`, also by a client made with a credential, which only
TLS 1.3 uses), RFC 5705 exporters, and a TLS 1.2 server.

With the feature on, the TLS 1.2 code is built into every program that
uses the client, whether or not it offers TLS 1.2, since it is reachable
from `Connection::new`; without the feature none of it is. Measured on
aarch64-apple-darwin in release, with the `get` example as it stood
before TLS 1.2 was added: its `__text` is 458 692 bytes before, 458 552
bytes without the feature and 483 568 bytes with it;
`size_of::<client::Connection<'_, '_, Verifier<'_>>>()` is 3 424 bytes
without the feature, as before, and 3 776 bytes with it.

## Security model

- Every secret of the key schedule is wiped when it is dropped. Moving
  to the next stage, and to the next generation of a traffic secret,
  takes the previous value by value and wipes it once the next one is
  derived. A Rust move is a byte copy, so a copy the compiler made on the
  stack before that point (for example while passing the value along) is
  not wiped by this crate. Intermediate values (HMAC states and outputs,
  `derived` salts) are wiped before the function that made them returns. `Debug` on a secret prints only its
  type name; on a `TrafficKey`, the AEAD.
- A received `Finished.verify_data` is compared in time that does not
  depend on where it differs.
- In TLS 1.2 the client's ephemeral private keys are wiped as soon as
  the shared secret is computed from the `ServerKeyExchange`, whose
  signature is verified first; the premaster and master secrets as soon
  as the key block and both `verify_data` values are derived, before the
  server's `ChangeCipherSpec`; the key block when the server's record
  cipher is made from it at that `ChangeCipherSpec`; the expected
  `verify_data` once the server's `Finished` is checked; and the IV of a
  TLS 1.2 record cipher on drop.
  The server's `ChangeCipherSpec` is taken only once the client's
  `Finished` is out.

- Keys are wiped when a `RecordCipher` is dropped: the IV here, the AEAD
  key by `torajs-crypto`; the per-record nonce is wiped after each use.
  `Debug` on a `RecordCipher` prints the algorithm, the sequence number
  and whether the cipher is closed.
- When authentication fails, the decrypted bytes are overwritten with
  zeros before `open` returns, so no unauthenticated plaintext reaches
  the caller. Which check failed is not told apart. A record that
  authenticates but is refused for its content (no content type, an
  inner type other than the three allowed, an empty handshake or alert)
  is overwritten with zeros the same way.
- A `Connection` wipes each traffic secret and record key when a
  `KeyUpdate` replaces it, and all of them when it fails or is dropped;
  on failure the key the client writes under goes once the alert for
  the error, if any, is written. Application data is decrypted in the
  receive buffer and written in the send buffer, both the caller's:
  wiping what stays there is up to the caller.
- A `SigningKey` wipes its private key on drop. A client made with a
  credential draws 32 more bytes from the caller's entropy source with
  its `ClientHello` and, for each handshake, keys the generator of its
  signature's randomness with them and the transcript up to the
  `ServerHello`; the generator is the server's, and both are wiped on
  drop. A server
  connection draws 32 bytes from the caller's entropy source when it is
  made and expands them with HMAC-SHA-256 in counter mode into its
  `Random`, its ephemeral key and the randomness of its signature
  (the RFC 6979 additional data of ECDSA, the salt and blinding of
  RSASSA-PSS); the expansion key is wiped on drop.
- Hardware instructions are used only when the `CpuFeatures` value the
  caller passes vouches for them; `CpuFeatures::portable()` forces the
  portable code.

## Client certificates

A client made with `ClientHello::with_credential` answers a
`CertificateRequest` that comes during a TLS 1.3 handshake with its
certificate chain and a `CertificateVerify` (§4.4.2, §4.4.3). The
credential is the `Credential` a server uses: the chain as DER
certificates, end-entity first, and a `SigningKey` read from PKCS #8,
both borrowed from the caller.

```rust
use torajs_crypto::rand::EntropySource;
use torajs_tls::client::{ClientConfig, ClientHello};
use torajs_tls::{Credential, Error, SigningKey};

/// The first message of a client that shows `chain` when asked.
fn hello<'a>(
    config: ClientConfig<'a>,
    chain: &'a [&'a [u8]],
    key: &'a SigningKey,
    entropy: &mut impl EntropySource,
) -> Result<ClientHello<'a>, Error> {
    ClientHello::with_credential(config, Credential::new(chain, key)?, entropy)
}
```

- The `ClientHello` is byte for byte the one `ClientHello::new` makes,
  and a server that asks for no certificate sees the same handshake; the
  credential is read only once a `CertificateRequest` has come. A client
  made with `ClientHello::new` answers a request as before, with an
  empty `Certificate`.
- The signature scheme is the first of the credential's
  (`Credential::with_signing_schemes`) that its key signs with and the
  request lists: ECDSA with the key's curve, or RSASSA-PSS
  (`rsa_pss_rsae_*`) for an RSA key. `rsa_pkcs1_*` and `rsa_pss_pss_*`
  are never used, whatever the request lists.
  `client::Connection::local_signature_scheme` tells which scheme
  signed, and is `None` when no certificate was sent.
- When the request lists no scheme the credential signs with, the
  handshake fails with `Error::HandshakeFailure` (`handshake_failure`)
  and no `Certificate` is sent. RFC 8446 §4.4.2 would let the client go
  on with an empty `Certificate`; this crate does not, on purpose: a
  caller that configured a credential asked to be authenticated, and
  an anonymous connection would only fail later, in the application.
- The `certificate_authorities` and `signature_algorithms_cert` of the
  request are not acted on: the client has one credential, and whether
  the server takes it is the server's to say.
- The `Certificate`, `CertificateVerify` and `Finished` go out in as
  many records as the server's `record_size_limit` and
  `set_max_send_fragment` ask for. The send buffer has to hold them
  all at once: the chain, 8 bytes for its framing and 5 for each
  certificate, a signature of up to 520 bytes with its framing, the
  `Finished`, and 22 bytes for each record; `Error::BufferTooSmall`
  ends a handshake whose buffer is shorter.

## Not in this release

Session resumption: tickets are dropped and no pre-shared key is
offered. A client certificate is sent during a TLS 1.3 handshake only:
post-handshake authentication (§4.6.2) is not offered, so a
`CertificateRequest` after the handshake is refused, and a TLS 1.2
handshake answers one with an empty `Certificate`. Ending a
connection with `user_canceled` (§6.1) has no API; `close` sends
`close_notify`. TLS 1.1 and earlier, a TLS 1.2 server and 0-RTT are not
planned; the TLS 1.2 client is behind the `tls12` feature.

The server accepts no pre-shared key and sends no session ticket, asks
for no client certificate after the handshake (§4.6.2), and sends no
`status_request` answer. A
client that offers early data gets a full handshake: the server skips
its 0-RTT records, those it cannot open under the client's handshake
key, or every protected record before the second `ClientHello` after a
`HelloRetryRequest`, up to 16 384 bytes of fragments, beyond which the
connection fails with `unexpected_message` (§4.2.10, §4.6.1). It drops
up to 32 dummy `change_cipher_spec` records during the handshake; the
33rd fails the connection with `unexpected_message`, a resource bound
rather than an RFC 8446 rule. It holds
one certificate chain; choosing one by
`server_name` is the caller's, before the connection is made.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

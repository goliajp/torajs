# torajs-tls

TLS 1.3 ([RFC 8446](https://www.rfc-editor.org/rfc/rfc8446)) for
`no_std` Rust, without I/O, without an allocator and without unsafe code.
The crate reads and writes bytes in buffers the caller owns; moving those
bytes over a socket, a pipe or an event loop is the caller's job. The
only dependency is `torajs-crypto`, which provides the AEAD ciphers.

This release holds the layers under the handshake state machine and the
client's first message:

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
  signature schemes, middlebox compatibility mode), `DnsName` (a host
  name checked for `server_name`) and `ClientHello`, which draws the
  `Random`, the `legacy_session_id`, an X25519 key share and the seed of
  a P-256 key from the caller's entropy source and writes the message,
  or the record that carries it, into the caller's buffer (§4.1.2). It
  offers TLS 1.3 only, the groups X25519 and P-256 with an X25519 key
  share, and no pre-shared key. `ServerHelloMessage` parses the server's
  reply, a `ServerHello` or a `HelloRetryRequest` (§4.1.3, §4.1.4);
  `ClientHello::retry` checks a `HelloRetryRequest` and writes the second
  `ClientHello`, and `ClientHello::agree` checks a `ServerHello` and
  computes the X25519 or P-256 `SharedSecret` the handshake secret is
  extracted from.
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
- Hardware instructions are used only when the `CpuFeatures` value the
  caller passes vouches for them; `CpuFeatures::portable()` forces the
  portable code.

## Not in this release

The rest of the handshake: the client state machine that drives the
messages after the `ServerHello` (including the dummy
`change_cipher_spec` of the compatibility mode), certificate
verification (through `torajs-x509`), the KeyUpdate message and the
session API. TLS 1.2 and earlier, 0-RTT, and record size limits
negotiated by extension (RFC 8449) are not planned.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

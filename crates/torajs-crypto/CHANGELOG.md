# Changelog

All notable changes to `torajs-crypto` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-11-28

### Added

- `sha2`: SHA-256, SHA-384 and SHA-512 (FIPS 180-4), streaming types and
  one-shot functions; the SHA-256 block function uses the ARMv8 SHA-256
  instructions when the target enables `sha2` at build time.
- `Digest` trait (sealed) shared by the SHA-2 types.
- `hmac`: `Hmac<D>` with constant-time `verify` and `verify_truncated`.
- `hkdf`: `Hkdf<D>` with `extract`, `from_prk`, `expand` and
  `expand_parts`.
- `ct`: `Choice`, `ct_eq`, `ct_select`, `cmov`, and `ct::zeroize`.
- `rand`: the `EntropySource` trait and `EntropyError`.
- `cpu`: `CpuFeatures` and `Feature`, including `Feature::Aarch64Neon`,
  `Feature::Aarch64Dit`, `Feature::Aarch64Sb` and `Feature::X86Ssse3`.
- `cpu::with_data_independent_timing`: runs a closure with Arm
  `PSTATE.DIT` set (followed by a speculation barrier) and restores the
  previous value; nested scopes leave the bit as they found it. The AEAD
  keys enter the same scope for key setup, `seal` and `open` when their
  `CpuFeatures` vouches for `Feature::Aarch64Dit`.
- `aead`: the sealed `Aead` trait (`seal` / `open` in place, 96-bit nonce,
  128-bit tag), `AeadError`, `NONCE_LEN`, `TAG_LEN`.
- `aes`: the AES block cipher (FIPS 197) as `Aes128`, `Aes192` and
  `Aes256`, with `encrypt_block` / `decrypt_block` on one 16-byte block and
  `encrypt_blocks` / `decrypt_blocks` on a slice of blocks, in place. The
  constructor takes a `CpuFeatures` and uses the ARMv8 AES instructions or
  AES-NI when it vouches for them; the portable code is bitsliced in both
  directions. No mode of operation is included.
- `chacha20poly1305`: `ChaCha20Poly1305` (RFC 8439). The constructor takes
  a `CpuFeatures`; on AArch64 with NEON the keystream runs on vector
  registers, twelve blocks at a time on bulk data.
- `gcm`: `Aes128Gcm`, `Aes192Gcm`, `Aes256Gcm` (NIST SP 800-38D), with
  `seal_with_iv` / `open_with_iv` for IVs of any non-zero length and
  `open_with_iv_truncated` for the shorter tags SP 800-38D allows. The
  constructors take a `CpuFeatures`; on AArch64 with AES and PMULL, and on
  x86-64 with AES-NI, PCLMULQDQ and SSSE3, the hardware path is used,
  otherwise bitsliced AES and a table-free GHASH.
- `x25519`: X25519 (RFC 7748) with `SecretKey` (`generate`, `from_bytes`,
  `public_key`, `agree`), `SharedSecret`, the `x25519` function and the
  `LowOrderPoint` error for peer keys that give an all-zero secret. Both
  key types are wiped on drop.
- `p256`: P-256 (secp256r1) Diffie-Hellman with `PublicKey` (`from_sec1`
  for uncompressed and compressed SEC1 points, `to_sec1_uncompressed`),
  `SecretKey` (`generate`, `from_bytes`, `to_bytes`, `public_key`,
  `agree`), `SharedSecret`, and the `InvalidPublicKey` / `InvalidSecretKey`
  errors. Public keys off the curve, with a coordinate of `p` or more, or
  at infinity are rejected when decoded; the secret key and shared secret
  are wiped on drop.
- `p256`: ECDSA verification (FIPS 186-5) with `PublicKey::verify` over a
  caller-computed digest, `Signature` (`from_der` for strict DER,
  `from_bytes` for the fixed-length `r || s` form, `to_der`, `to_bytes`),
  `MAX_DER_LEN` and the `InvalidSignature` error. BER encodings, negative
  or redundantly padded integers, trailing bytes, and `r` or `s` outside
  `[1, n - 1]` are rejected.
- `p384`: P-384 (secp384r1) with the API of `p256`: `PublicKey`
  (`from_sec1`, `to_sec1_uncompressed`, `verify`), `SecretKey`
  (`generate`, `from_bytes`, `to_bytes`, `public_key`, `agree`),
  `SharedSecret`, `Signature` (`from_der`, `from_bytes`, `to_der`,
  `to_bytes`), `ELEMENT_LEN`, `UNCOMPRESSED_LEN`, `MAX_DER_LEN`, and the
  `InvalidPublicKey` / `InvalidSecretKey` / `InvalidSignature` errors.
- `p256`, `p384`: ECDSA signing (FIPS 186-5) with `SecretKey::sign` over a
  caller-computed digest. Nonces follow RFC 6979 over HMAC-SHA-256
  (P-256) or HMAC-SHA-384 (P-384), with 32 bytes from the caller's
  `EntropySource` as the additional data of §3.6; the private key and the
  nonce are used only in constant-time code, and `s` is not normalized.
- `rsa`: RSA public keys (`PublicKey::new` from the big-endian modulus and
  exponent, `modulus_len`) and RSASSA-PKCS1-v1_5 verification
  (`PublicKey::verify_pkcs1v15`, RFC 8017 §8.2.2) over SHA-256, SHA-384 or
  SHA-512, with `MIN_MODULUS_BITS`, `MAX_MODULUS_BITS` and the
  `InvalidPublicKey` / `InvalidSignature` errors. Moduli must be odd and
  1024 to 4096 bits, exponents odd and from 3 to 2^64 - 1; a signature
  must be exactly the modulus length and below the modulus, and the
  recovered encoded message is compared whole with the expected one.
  RSASSA-PSS verification (`PublicKey::verify_pss`, RFC 8017 §8.1.2) with
  MGF1 over the message hash and a salt length given by the caller (no
  detection of the salt length).
- `rsa`: signing. `PrivateKey::new` builds a key from the big-endian
  `n`, `e`, `p`, `q`, `dP`, `dQ` and `qInv` of an `RSAPrivateKey` and
  checks them (`p q = n`, CRT exponents below their primes,
  `qInv q = 1 mod p`, and a trial signature); `InvalidPrivateKey` reports
  a failed check. `PrivateKey::sign_pss` (RFC 8017 §8.1.1, MGF1 over the
  message hash, salt length given by the caller and drawn from an
  `EntropySource`) and `PrivateKey::sign_pkcs1v15` (§8.2.1) write a
  `modulus_len`-byte signature into a caller buffer and return its
  length, or a `SignError` (`BufferTooSmall`, `SaltTooLong`, `Entropy`,
  `Fault`; non-exhaustive). The private-key operation runs in constant
  time on the CRT components, is blinded, and is checked against the
  public key before the signature is written. `PrivateKey::public_key`
  and `PrivateKey::modulus_len`. The key is wiped on drop. An entropy
  source whose output is rejected 128 times in a row as a blinding factor
  is reported as `SignError::Entropy` instead of looped on.
- `Hash` for the public data types that implement `Eq`: the public keys
  and signatures of `p256`, `p384` and `rsa`, and every error type.
  Secret-holding types still implement neither `PartialEq` nor `Hash`.
- Conversion traits beside the named methods: `From<[u8; 32]>` for
  `x25519::SecretKey`, `TryFrom<&[u8; ELEMENT_LEN]>` for the `p256` and
  `p384` `SecretKey`, `TryFrom<&[u8; 2 * ELEMENT_LEN]>` for the `p256` and
  `p384` `Signature`, and `AsRef<[u8]>` for every `SharedSecret`.
- `Clone` for the secret-holding types that lacked it: the AEAD keys
  `Aes128Gcm`, `Aes192Gcm`, `Aes256Gcm` and `ChaCha20Poly1305`, the
  `x25519`, `p256` and `p384` `SecretKey` and `SharedSecret`. As with
  `Hmac` and `Hkdf`, a clone holds its own copy of the secret and wipes it
  when that copy drops.
- Inherent `const fn new`, `update`, `chain` and `finish` on `Sha256`,
  `Sha384` and `Sha512`, forwarding to `Digest`, so streaming hashing does
  not need the trait in scope.
- `x25519::PublicKey`, a newtype over the 32-byte u-coordinate (`Clone`,
  `Copy`, `Eq`, `Hash`, `Debug` as hex, `from_bytes`, `as_bytes`,
  `From<[u8; 32]>`, `AsRef<[u8]>`), so a public key can no longer be
  passed where a private key is expected.

### Changed

- `gcm` on AArch64: the hardware engine reads the round keys and hash
  powers from the key instead of copying them to the stack for each call,
  and `seal` and `open` clear the stack they ran on before they return,
  so none leaves a round key, hash power, GHASH state, tag mask or
  keystream block on the stack.
- `p256`, `p384`: scalar multiplication uses 5-bit signed (Booth) windows
  over a 16-entry table instead of 4-bit unsigned windows, still reading
  every table entry for each window.
- `p256`: multiples of the generator (`SecretKey::public_key`,
  `SecretKey::sign` and the `[u1] G` half of `PublicKey::verify`) use a
  comb over a precomputed table of 352 affine points (22 KiB) with 6-bit
  signed windows, reading the whole 32-entry table for each window.
- `p384`: multiples of the generator use the same comb over a table of
  352 affine points (33 KiB).
- `p256`, `p384`: inversion modulo the field prime (converting a result
  point to affine coordinates) and modulo the group order (the ECDSA
  `k^-1` and `s^-1`) follows a fixed addition chain for `p - 2` and
  `n - 2` instead of a square-and-multiply over every exponent bit; the
  sequence of operations is still the same for every input.
- `aead`: `Aead::KEY_LEN` is replaced by the inherent constants
  `ChaCha20Poly1305::KEY_LEN`, `Aes128Gcm::KEY_LEN`, `Aes192Gcm::KEY_LEN`
  and `Aes256Gcm::KEY_LEN`, so `Aead` is dyn-compatible (`&dyn Aead`).
- `x25519` (breaking): `SecretKey::public_key` returns `PublicKey` instead
  of `[u8; 32]`, and `SecretKey::agree` takes `&PublicKey` instead of
  `&[u8; 32]`. The `x25519(scalar, u)` function still takes and returns
  raw bytes.
- `#[must_use]` on the functions whose only effect is their return value:
  constructors, encoders, accessors, `ct_eq`, `ct_select`, `Choice`'s
  conversions, `CpuFeatures::has`, `Digest::digest`, `Hmac::mac` and the
  one-shot hashes. Ignoring one of these results now warns.

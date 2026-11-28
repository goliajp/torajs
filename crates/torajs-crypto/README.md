# torajs-crypto

Cryptographic primitives for `no_std` Rust with no dependencies and no
allocator.

- SHA-256, SHA-384, SHA-512 (FIPS 180-4), streaming and one-shot
- HMAC (RFC 2104) over any of them, with constant-time tag verification
- HKDF extract and expand (RFC 5869)
- AES-128-GCM, AES-192-GCM and AES-256-GCM (NIST SP 800-38D), with an
  AArch64 path on the AES and PMULL instructions and an x86-64 path on
  AES-NI and PCLMULQDQ
- the AES block cipher itself (FIPS 197) with 128-, 192- and 256-bit keys,
  encryption and decryption of 16-byte blocks for callers that build
  their own mode of operation, on the same hardware paths and a bitsliced
  portable one
- ChaCha20-Poly1305 (RFC 8439), with an AArch64 NEON keystream
- X25519 Diffie-Hellman (RFC 7748), a constant-time Montgomery ladder that
  rejects low-order peer keys
- P-256 Diffie-Hellman (SEC1, NIST SP 800-56A): complete projective point
  formulas, constant-time scalar multiplication (a comb over a 22 KiB
  precomputed table for the generator, signed 5-bit windows for other
  points), and SEC1 public keys (uncompressed and compressed) checked
  against the curve
- P-256 ECDSA verification (FIPS 186-5) of signatures in strict DER or the
  fixed-length `r || s` form, with DER encoding of signatures
- P-256 ECDSA signing with RFC 6979 nonces hedged with caller-supplied
  randomness (RFC 6979 §3.6), constant-time in the private key and nonce
- P-384 Diffie-Hellman, ECDSA signing and ECDSA verification, the same API
  and the same generic arithmetic as P-256 (the generator comb over a
  33 KiB table)
- RSASSA-PKCS1-v1_5 and RSASSA-PSS signature verification (RFC 8017) with
  SHA-256, SHA-384 or SHA-512 (PSS: MGF1 over the same hash, salt length
  given by the caller), for 1024- to 4096-bit moduli, on the stack
- RSASSA-PKCS1-v1_5 and RSASSA-PSS signing with a private key in CRT form
  (`p`, `q`, `dP`, `dQ`, `qInv`): constant-time fixed-window
  exponentiation, base blinding with caller-supplied randomness, and every
  signature checked against the public key before it is returned
- constant-time comparison and selection, and a wiping routine for secrets
- an `EntropySource` trait for callers to supply randomness
- a `CpuFeatures` value for callers to supply detected CPU capabilities

## Usage

```rust
use torajs_crypto::hkdf::Hkdf;
use torajs_crypto::hmac::Hmac;
use torajs_crypto::sha2::{Sha256, Sha384, sha256};

fn main() -> Result<(), Box<dyn core::error::Error>> {
    // hashing
    let digest = sha256(b"hello");
    let streamed = Sha256::new().chain(b"hel").chain(b"lo").finish();
    assert_eq!(digest, streamed);

    // HMAC
    let tag = Hmac::<Sha384>::mac(b"key", b"message");
    assert!(Hmac::<Sha384>::new(b"key").chain(b"message").verify(&tag).is_ok());

    // HKDF
    let prk = Hkdf::<Sha256>::extract(b"salt", b"input keying material");
    let mut okm = [0u8; 32];
    prk.expand(b"context", &mut okm)?;

    // AEAD, in place on a caller-owned buffer
    use torajs_crypto::Aead;
    use torajs_crypto::cpu::CpuFeatures;
    use torajs_crypto::gcm::Aes128Gcm;

    let key = Aes128Gcm::new(&[0x42; 16], CpuFeatures::compile_time());
    let mut record = *b"hello";
    let tag = key.seal(&[0; 12], b"header", &mut record)?;
    key.open(&[0; 12], b"header", &mut record, &tag)?;
    assert_eq!(&record, b"hello");
    Ok(())
}
```

## Design

The crate performs no I/O and has no global state. It does not read a
clock, a random source, or CPU identification registers. Anything that
depends on the environment is passed in:

- **Randomness.** Functions that need random bytes take
  `&mut impl EntropySource`. A failing source returns `EntropyError` to the
  caller; the crate never aborts.
- **CPU features.** `CpuFeatures` is the value hardware code paths take
  to choose an implementation. `CpuFeatures::portable()` and
  `CpuFeatures::compile_time()` are safe; adding a feature bit is `unsafe`,
  because claiming a feature the CPU lacks would execute an unsupported
  instruction. The AES-GCM constructors take one: with both
  `Aarch64Aes` and `Aarch64Pmull` set they use the ARMv8 AES and PMULL
  instructions, with `X86Aes`, `X86Pclmulqdq` and `X86Ssse3` set the
  x86-64 AES-NI and PCLMULQDQ instructions, otherwise the portable code. The ChaCha20-Poly1305
  constructor takes one too and runs the keystream on NEON when
  `Aarch64Neon` is set. With `Aarch64Dit` set, both AEADs switch on
  Arm data-independent timing (`PSTATE.DIT`) for key setup, sealing and
  opening, and restore the previous state afterwards;
  `cpu::with_data_independent_timing` does the same around any closure.
  The SHA-256 ARMv8 path is
  still selected at compile time (`target_feature = "sha2"`).

All buffers are provided by the caller. Nothing allocates.

## Security model

- Operations on secret data (keys, MAC states, derived secrets) run in time
  that depends only on public lengths: no secret-dependent branches,
  indices or early-exit comparisons. Comparisons and selections go through
  the `ct` module.
- No secret indexes a table. The portable AES is bitsliced (the S-box is a
  Boolean circuit evaluated on all bytes at once) and the portable GHASH
  multiplies with integer instructions on masked operands.
- Tag verification (`Hmac::verify`, `Hmac::verify_truncated`, AEAD `open`)
  compares in constant time. A failed `open` overwrites the caller's buffer
  with zeros, so unauthenticated plaintext never reaches the caller.
- RSA signing exponentiates with fixed 4-bit windows, reading every table
  entry for each window, multiplies the input by `r^e` for a fresh random
  `r` and the result by `r^-1`, and returns a signature only when it
  verifies under the public key, so a computation fault cannot reveal a
  prime factor. The bit lengths of `p` and `q` are treated as public.
- RSA signing runs on the stack: with a 4096-bit key, measured in a
  release build on aarch64 Linux, a signature peaks at about 15 KiB and
  building the key and then signing at about 27 KiB; other targets and
  debug builds differ. Without a guard page below the stack, as on many
  `no_std` targets, an overflow silently overwrites the memory below it,
  so leave the signing thread a clear margin above these figures.
- Types that hold key material (`Hmac`, `Hkdf`, the AEAD key types, the
  X25519, P-256 and P-384 `SecretKey` and `SharedSecret`, the RSA
  `PrivateKey`) wipe
  it on drop with volatile writes, so the wipe is not optimized away.
  Named stack buffers that hold keystream or GHASH state are wiped the same
  way; copies of registers the compiler spills to the stack are not.
- `Debug` output of state and key types prints the type name only.

`unsafe` is denied crate-wide. Unsafe code exists in the wiping routine
(`ct::zeroize`) and in the hardware modules: the AArch64 SHA-256 block
function, compiled only when the target enables the `sha2` feature at build
time, the AArch64 AES and GHASH code, reached only through a `CpuFeatures`
value that vouches for the AES and PMULL instructions, the x86-64 AES and
GHASH code, reached only through one that vouches for AES-NI, PCLMULQDQ and
SSSE3, the NEON ChaCha20 code, reached only through one that vouches for
NEON, and the `PSTATE.DIT` register accesses, reached only through one that
vouches for `FEAT_DIT`.
`CpuFeatures::with` is declared `unsafe fn` as a caller contract and
contains no unsafe code.

## Non-goals

- Protection against power analysis, fault injection (beyond the check of
  every RSA signature against the public key), or speculative execution
  attacks.
- Legacy algorithms (MD5, SHA-1).
- Runtime CPU feature detection; that belongs to the caller.
- RSA encryption and decryption (OAEP or PKCS#1 v1.5), multi-prime RSA
  keys and RSA key generation.

## Testing

Unit tests cover the FIPS 180-4 examples, all RFC 4231 HMAC test cases and
all RFC 5869 SHA-256 HKDF test cases, the FIPS 197 AES examples, the
SP 800-38D GCM examples, the RFC 8439 ChaCha20 / Poly1305 / AEAD examples,
and the RFC 7748 X25519 vectors (single-call, iterated 1 and 1000 times, and
the Diffie-Hellman example; the one-million-iteration vector is an ignored
test), and P-256 multiples of the generator (the NIST point-multiplication
vectors, `[n - 1]G = -G`, `[n]G` at infinity) with SEC1 round trips and
rejections, the RFC 6979 P-256 / SHA-256 signature, and one rejection test
per kind of non-DER signature encoding, and the same checks on P-384 against
values computed independently, ECDSA signing against the RFC 6979 A.2.5
(P-256 / SHA-256) and A.2.6 (P-384 / SHA-384) nonces and signatures for
"sample" and "test", signatures over digests longer and shorter than the
group order and with additional data computed independently, a nonce that
gives `s = 0` and must be replaced, and sign-then-verify round trips over
random keys and digests, and RSA PKCS#1 v1.5 signatures under 1024-, 1031-
and 4095-bit keys made independently, with rejections of signatures of the
wrong length or not below the modulus, and RSA-PSS signatures made with
OpenSSL under 1025- and 1031-bit keys (salts of 0 to 62 bytes, SHA-256,
SHA-384 and SHA-512), with rejections of a wrong salt length, of an encoded
message one bit too long and of a masked data block with a bit set above the
encoded message length. RSA signing is checked against signatures OpenSSL
made of "abc" under its own 1024- to 4096-bit keys (PKCS#1 v1.5 and PSS
with an empty salt byte for byte, PSS with a hash-length salt by verifying
in both directions, and fixed-salt PSS signatures of this crate that
OpenSSL verified), and against PKCS#1 v1.5 signatures computed with
Python's integers under keys whose primes have different limb counts or
come in either order; tests also cover inconsistent key components, a key
corrupted after it was built (the fault check refuses to sign), a failing
entropy source and the salt and buffer limits. `tests/wycheproof.rs`,
`tests/wycheproof_aead.rs`, `tests/wycheproof_aes.rs`,
`tests/wycheproof_x25519.rs`,
`tests/wycheproof_ec.rs`, `tests/wycheproof_rsa.rs` and
`tests/wycheproof_rsa_pss.rs` run the Project Wycheproof HMAC, HKDF,
AES-GCM, ChaCha20-Poly1305, AES-CBC (the mode written in the test on the
block cipher), X25519, P-256 and P-384 ECDH (`ecpoint`
encoding), P-256 ECDSA with SHA-256 and P-384 ECDSA with SHA-384 (DER and
P1363 signatures), RSA PKCS#1 v1.5 (2048-, 3072- and 4096-bit keys with
SHA-256, SHA-384 and SHA-512) and RSA-PSS (2048-, 3072- and 4096-bit keys,
MGF1 over the message hash, the eight `rsa_pss_*_mgf1_*` files) vectors (the
JSON files under `tests/data` come from Project Wycheproof and are licensed
under Apache-2.0); AES-GCM and ChaCha20-Poly1305 vectors run on both the
portable and the hardware path. A unit test compares the two AES-GCM paths
on 100 000 random inputs, another the two ChaCha20 keystreams on every
length up to 1100 bytes and some longer ones. Build with
`RUSTFLAGS="--cfg torajs_crypto_portable"` to test the portable code on
hardware that would otherwise take an accelerated path.

Two ignored test targets hold measurements: `tests/dudect/` (statistical
constant-time checks after dudect) and `tests/throughput.rs` (sealing 16 KiB
records).

## Minimum supported Rust version

Rust 1.88.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

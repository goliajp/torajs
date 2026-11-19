# torajs-flate

DEFLATE compression, decompression and checksums for `no_std` Rust with
no dependencies and no allocator.

- a streaming DEFLATE decoder (RFC 1951): stored, fixed and dynamic
  blocks, input and output split at any byte, its own 32 KiB window
- the zlib (RFC 1950) and gzip (RFC 1952) framings: header checks
  (compression method 8 only, every gzip header flag), the Adler-32 or
  CRC-32 and length trailer, and an error for any data after the end of
  the stream, including a second gzip member
- a streaming DEFLATE encoder for the same three formats at levels 0 to
  9: hash-chain match finding, greedy at levels 1 to 3, one search past
  each match on a four-byte hash at 4 to 6, lazy evaluation at 7 to 9
  (zlib's parameters outside 4 to 6), and each block written as the shortest of stored, fixed and
  dynamic Huffman
- CRC-32 as used by gzip: slicing-by-8 tables computed at compile time,
  and the AArch64 CRC32 instructions when the caller vouches for them
- Adler-32 (RFC 1950)
- a `CpuFeatures` value for callers to supply detected CPU capabilities

Malformed and truncated input is answered with an error, never a panic;
once a decoder returns an error it returns the same error until it is
reset.

## Usage

The decoder state is a fixed-size block of plain integers
(`Inflate::SIZE` bytes, about 44 KiB) that lives in memory the caller
provides. All-zero bytes are a valid state that has not been reset yet.

```rust
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::inflate::Inflate;
use torajs_flate::{Flush, Format, Status};

// "hello\n" compressed with a fixed-Huffman block
let input = [0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0xe7, 0x02, 0x00];

let mut mem = vec![0u64; Inflate::SIZE.div_ceil(8)];
// SAFETY: a `u64` buffer reinterpreted as bytes of the same length.
let bytes = unsafe {
    core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8)
};
// SAFETY: `bytes` is zeroed, 8-byte aligned and at least `SIZE` long.
let d = unsafe { Inflate::from_zeroed(bytes) };
d.reset(Format::Raw, CpuFeatures::compile_time());

let mut out = Vec::new();
let mut buf = [0u8; 4];
let mut rest = &input[..];
loop {
    let p = d.inflate(rest, &mut buf, Flush::Finish)?;
    out.extend_from_slice(&buf[..p.produced]);
    rest = &rest[p.consumed..];
    if p.status == Status::Done {
        break;
    }
}
assert_eq!(out, b"hello\n");
# Ok::<(), torajs_flate::inflate::InflateError>(())
```

Checksums:

```rust
use torajs_flate::adler32::adler32;
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::crc32::crc32;

assert_eq!(crc32(CpuFeatures::compile_time(), b"123456789"), 0xCBF4_3926);
assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
```

Compressing works the same way, with a larger state
(`Deflate::SIZE` bytes, about 304 KiB):

```rust
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::{Deflate, Level};
use torajs_flate::{Flush, Format, Status};

let mut mem = vec![0u64; Deflate::SIZE.div_ceil(8)];
// SAFETY: a `u64` buffer reinterpreted as bytes of the same length.
let bytes = unsafe {
    core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), mem.len() * 8)
};
// SAFETY: `bytes` is zeroed, 8-byte aligned and at least `SIZE` long.
let e = unsafe { Deflate::from_zeroed(bytes) };
e.reset(Format::Zlib, Level::DEFAULT, CpuFeatures::compile_time());

let mut out = Vec::new();
let mut buf = [0u8; 16];
let mut rest = &b"to be or not to be, that is the question"[..];
loop {
    let p = e.deflate(rest, &mut buf, Flush::Finish)?;
    out.extend_from_slice(&buf[..p.produced]);
    rest = &rest[p.consumed..];
    if p.status == Status::Done {
        break;
    }
}
assert_eq!(out[..2], [0x78, 0x9c]);
# Ok::<(), torajs_flate::deflate::DeflateError>(())
```

## Non-goals

- allocation: buffers and the encoder and decoder states come from the
  caller
- Brotli
- preset dictionaries (a zlib header that asks for one is an error)
- multi-member gzip files

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

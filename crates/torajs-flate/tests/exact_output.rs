//! Output buffers sized around the exact decompressed length: a buffer
//! that holds the whole output must end the stream in the same call,
//! including the end-of-block code and the zlib or gzip trailer that
//! follow the last byte; one byte short must ask for more output and
//! finish on a one-byte buffer.

mod common;

use common::{BitWriter, Decoder, deflate_all, text};
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::Level;
use torajs_flate::inflate::InflateError;
use torajs_flate::{Flush, Format, Status};

const FORMATS: [Format; 3] = [Format::Raw, Format::Zlib, Format::Gzip];

/// Block type of the first block of a raw stream (RFC 1951 §3.2.3).
fn first_btype(raw: &[u8]) -> u8 {
    (raw[0] >> 1) & 3
}

/// Short enough that the encoder picks the fixed code (block type 1).
fn fixed_original() -> Vec<u8> {
    b"hello, hello, hello world".to_vec()
}

/// Long enough that the encoder picks a dynamic code (block type 2).
fn dynamic_original() -> Vec<u8> {
    text(20000, 12)
}

/// An encoded stream whose first block has block type `btype`.
fn encoded(format: Format, original: &[u8], btype: u8) -> Vec<u8> {
    assert_eq!(
        first_btype(&deflate_all(Format::Raw, Level::DEFAULT, original)),
        btype
    );
    deflate_all(format, Level::DEFAULT, original)
}

/// Bytes of the container trailer: Adler-32 for zlib, CRC-32 and
/// `ISIZE` for gzip.
fn trailer_len(format: Format) -> usize {
    match format {
        Format::Zlib => 4,
        Format::Gzip => 8,
        _ => 0,
    }
}

/// Decodes `data` in one call with an output buffer of exactly `n`
/// bytes and returns the call's progress and output.
fn one_call(format: Format, data: &[u8], n: usize) -> (torajs_flate::Progress, Vec<u8>) {
    let mut d = Decoder::new(format, CpuFeatures::compile_time());
    let mut out = vec![0u8; n];
    let p = d
        .state()
        .inflate(data, &mut out, Flush::Finish)
        .expect("valid stream");
    out.truncate(p.produced);
    (p, out)
}

/// The three buffer sizes around `original.len()`.
fn check_sizes(format: Format, data: &[u8], original: &[u8]) {
    let n = original.len();

    // exactly the decompressed length
    let (p, out) = one_call(format, data, n);
    assert_eq!(
        (p.status, p.produced, p.consumed),
        (Status::Done, n, data.len()),
        "{format:?}: exact buffer"
    );
    assert_eq!(out, original);

    // one byte more
    let (p, out) = one_call(format, data, n + 1);
    assert_eq!(
        (p.status, p.produced, p.consumed),
        (Status::Done, n, data.len()),
        "{format:?}: buffer one byte longer"
    );
    assert_eq!(out, original);

    // one byte short, then a one-byte buffer for the rest
    if n == 0 {
        return;
    }
    let mut d = Decoder::new(format, CpuFeatures::compile_time());
    let mut out = vec![0u8; n - 1];
    let p = d
        .state()
        .inflate(data, &mut out, Flush::Finish)
        .expect("valid stream");
    assert_eq!(
        (p.status, p.produced),
        (Status::NeedOutput, n - 1),
        "{format:?}: buffer one byte short"
    );
    assert_eq!(out[..], original[..n - 1]);
    let rest = &data[p.consumed..];
    let mut last = [0u8; 1];
    let q = d
        .state()
        .inflate(rest, &mut last, Flush::Finish)
        .expect("valid stream");
    assert_eq!(
        (q.status, q.produced, q.consumed),
        (Status::Done, 1, rest.len()),
        "{format:?}: one-byte buffer after the short one"
    );
    assert_eq!(last[0], original[n - 1]);
    assert!(d.state().is_done());
}

#[test]
fn stored_block() {
    // level 0 writes stored blocks only
    let original = text(300, 11);
    let data = deflate_all(Format::Raw, Level::NONE, &original);
    assert_eq!(first_btype(&data), 0);
    check_sizes(Format::Raw, &data, &original);
}

#[test]
fn fixed_block_every_format() {
    let original = fixed_original();
    for format in FORMATS {
        check_sizes(format, &encoded(format, &original, 1), &original);
    }
}

#[test]
fn dynamic_block_every_format() {
    let original = dynamic_original();
    for format in FORMATS {
        check_sizes(format, &encoded(format, &original, 2), &original);
    }
}

#[test]
fn fixed_block_ending_in_a_match() {
    // hand-built: 'a', then length 10 distance 1, then end of block, so
    // the last output byte comes from a match rather than a literal
    let mut w = BitWriter::default();
    w.bits(1, 1).bits(1, 2).fixed_sym(u32::from(b'a'));
    w.fixed_sym(264).code(0, 5).fixed_sym(256);
    check_sizes(Format::Raw, &w.finish(), b"aaaaaaaaaaa");
}

/// The full output and the end-of-block code fit, the trailer is not in
/// the input: the end-of-block code is read, and the call then runs out
/// of input rather than output.
fn check_trailer_missing(format: Format, data: &[u8], n: usize) {
    let body = &data[..data.len() - trailer_len(format)];
    let mut d = Decoder::new(format, CpuFeatures::compile_time());
    let mut out = vec![0u8; n];
    let p = d
        .state()
        .inflate(body, &mut out, Flush::More)
        .expect("valid stream");
    assert_eq!(
        (p.status, p.produced, p.consumed),
        (Status::NeedInput, n, body.len()),
        "{format:?}: more input follows"
    );
    let trailer = &data[body.len()..];
    let q = d
        .state()
        .inflate(trailer, &mut [], Flush::Finish)
        .expect("valid stream");
    assert_eq!(
        (q.status, q.produced, q.consumed),
        (Status::Done, 0, trailer.len())
    );

    let mut d = Decoder::new(format, CpuFeatures::compile_time());
    let e = d.state().inflate(body, &mut out, Flush::Finish);
    assert_eq!(
        e,
        Err(InflateError::UnexpectedEnd),
        "{format:?}: no input follows"
    );
}

#[test]
fn trailer_missing_after_exact_output() {
    // raw streams have no trailer: an exact buffer ends them outright
    for format in [Format::Zlib, Format::Gzip] {
        for (original, btype) in [(fixed_original(), 1), (dynamic_original(), 2)] {
            check_trailer_missing(format, &encoded(format, &original, btype), original.len());
        }
    }
}

#[test]
fn invalid_symbol_after_exact_output() {
    // only the fixed code has symbols 286 and 287: a dynamic header that
    // declares them fails earlier with `InvalidCodeCounts`
    let header: [&[u8]; 3] = [&[], &[0x78, 0x9c], &[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3]];
    for (format, head) in FORMATS.into_iter().zip(header) {
        for sym in [286, 287] {
            let mut w = BitWriter::default();
            w.bits(1, 1)
                .bits(1, 2)
                .fixed_sym(u32::from(b'a'))
                .fixed_sym(sym);
            let data = [head, &w.finish()].concat();
            let mut d = Decoder::new(format, CpuFeatures::compile_time());
            let mut out = [0u8; 1];
            let e = d.state().inflate(&data, &mut out, Flush::More);
            assert_eq!(e, Err(InflateError::InvalidSymbol), "{format:?} {sym}");
        }
    }
}

/// Feeds `data` one byte at a time with just the output still missing,
/// until all `n` bytes are out, then ends the stream with the rest of
/// the input and an empty output buffer. Returns `false`, having
/// checked nothing, when the call that wrote the last byte already
/// ended the stream.
fn empty_output_ends(format: Format, data: &[u8], n: usize) -> bool {
    let mut d = Decoder::new(format, CpuFeatures::compile_time());
    let mut out = vec![0u8; n];
    let (mut pos, mut total) = (0, 0);
    while total < n {
        let p = d
            .state()
            .inflate(&data[pos..pos + 1], &mut out[total..], Flush::More)
            .expect("valid stream");
        pos += p.consumed;
        total += p.produced;
        if total == n && p.status == Status::Done {
            return false;
        }
    }
    let rest = &data[pos..];
    let q = d
        .state()
        .inflate(rest, &mut [], Flush::Finish)
        .expect("valid stream");
    assert_eq!(
        (q.status, q.produced, q.consumed),
        (Status::Done, 0, rest.len()),
        "{format:?}: empty output buffer"
    );
    true
}

#[test]
fn empty_output_buffer_ends_the_stream() {
    for format in [Format::Zlib, Format::Gzip] {
        for (original, btype) in [(fixed_original(), 1), (dynamic_original(), 2)] {
            let data = encoded(format, &original, btype);
            assert!(
                empty_output_ends(format, &data, original.len()),
                "{format:?}"
            );
        }
    }

    // raw, fixed: "ab" ends at bit 19 and the end-of-block code at bit
    // 26, so the byte that completes 'b' does not complete the end
    let mut w = BitWriter::default();
    w.bits(1, 1)
        .bits(1, 2)
        .fixed_sym(u32::from(b'a'))
        .fixed_sym(u32::from(b'b'));
    w.fixed_sym(256);
    assert!(empty_output_ends(Format::Raw, &w.finish(), 2));

    // raw, dynamic: whether the end-of-block code shares a byte with the
    // last literal depends on the stream; some length must not
    let checked = (20000..20016).any(|n| {
        let original = text(n, 12);
        empty_output_ends(Format::Raw, &encoded(Format::Raw, &original, 2), n)
    });
    assert!(
        checked,
        "no raw dynamic stream left the end-of-block code for later"
    );
}

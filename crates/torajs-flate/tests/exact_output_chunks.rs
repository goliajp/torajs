//! Every output buffer size from one byte up to the whole output,
//! against every point at which the input can be split in two: the
//! output must come out byte for byte, all input must be consumed, and
//! the call that writes the last byte must end the stream whenever the
//! rest of the stream is in its input. Stopping on a full output buffer
//! must not lose bits already pulled from the input.

mod common;

use common::{Decoder, deflate_all, inflate_all, text};
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::Level;
use torajs_flate::{Flush, Format, Status};

/// Text with a 300-byte run repeated three times, so the encoder emits
/// matches of the maximum length 258 inside a dynamic block.
fn original() -> Vec<u8> {
    let run = text(300, 22);
    [text(800, 21), run.clone(), run.clone(), run, text(300, 23)].concat()
}

/// Decodes `data` split into `data[..cut]` and `data[cut..]`, offering
/// `chunk` bytes of output per call, and checks the result.
fn split_run(
    d: &mut Decoder,
    format: Format,
    data: &[u8],
    original: &[u8],
    cut: usize,
    chunk: usize,
) {
    d.state().reset(format, CpuFeatures::compile_time());
    let mut out = Vec::with_capacity(original.len());
    let mut buf = vec![0u8; chunk];
    let parts = [&data[..cut], &data[cut..]];
    let (mut part, mut pos, mut consumed) = (0, 0, 0);
    loop {
        let input = &parts[part][pos..];
        let flush = if part == 1 {
            Flush::Finish
        } else {
            Flush::More
        };
        let p = d
            .state()
            .inflate(input, &mut buf, flush)
            .unwrap_or_else(|e| panic!("{format:?} cut {cut} chunk {chunk}: {e}"));
        out.extend_from_slice(&buf[..p.produced]);
        pos += p.consumed;
        consumed += p.consumed;
        let rest_given = consumed - p.consumed + input.len() == data.len();
        if out.len() == original.len() && rest_given {
            assert_eq!(
                p.status,
                Status::Done,
                "{format:?} cut {cut} chunk {chunk}: last byte written with the rest of the stream in the input"
            );
        }
        match p.status {
            Status::Done => break,
            Status::NeedOutput => assert_eq!(p.produced, chunk),
            Status::NeedInput => {
                assert_eq!(pos, parts[part].len(), "NeedInput with input left");
                assert_eq!(part, 0, "NeedInput after Flush::Finish");
                (part, pos) = (1, 0);
            }
        }
    }
    assert_eq!(
        consumed,
        data.len(),
        "{format:?} cut {cut} chunk {chunk}: consumed"
    );
    assert!(
        out == original,
        "{format:?} cut {cut} chunk {chunk}: output differs"
    );
}

fn every_split(format: Format) {
    let original = original();
    let data = deflate_all(format, Level::DEFAULT, &original);
    assert_eq!(inflate_all(format, &data).expect("valid stream"), original);
    // N, the largest output buffer, is the whole output, so the sweep
    // ends on the single exact-size buffer
    let n = original.len();
    let mut d = Decoder::new(format, CpuFeatures::compile_time());
    for cut in 0..=data.len() {
        for chunk in 1..=n {
            split_run(&mut d, format, &data, &original, cut, chunk);
        }
    }
}

#[test]
fn raw_dynamic_every_chunk_and_split() {
    let original = original();
    let data = deflate_all(Format::Raw, Level::DEFAULT, &original);
    assert_eq!((data[0] >> 1) & 3, 2, "a dynamic block");
    every_split(Format::Raw);
}

#[test]
fn gzip_dynamic_every_chunk_and_split() {
    every_split(Format::Gzip);
}

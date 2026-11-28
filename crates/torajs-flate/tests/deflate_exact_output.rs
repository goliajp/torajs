//! Encoder output buffers sized around the exact compressed length, in
//! one call with all input and `Flush::Finish`: a buffer that holds the
//! whole stream must end it in that call; one byte short must ask for
//! more output and finish on a one-byte buffer.

mod common;

use common::{Encoder, deflate_all, text};
use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::Level;
use torajs_flate::{Flush, Format, Progress, Status};

const FORMATS: [Format; 3] = [Format::Raw, Format::Zlib, Format::Gzip];

type Row = (Status, usize, usize);

fn row(p: Progress) -> Row {
    (p.status, p.produced, p.consumed)
}

/// Returns, per probe, a label, the call's status / produced / consumed
/// and what they should be.
fn probes(format: Format, level: Level, input: &[u8]) -> Vec<(String, [Row; 2])> {
    let stream = deflate_all(format, level, input);
    let c = stream.len();
    let cpu = CpuFeatures::compile_time();
    let mut rows = Vec::new();

    for (size, label) in [(c, "exact"), (c + 1, "one byte longer")] {
        let mut e = Encoder::new(format, level, cpu);
        let mut out = vec![0u8; size];
        let p = e
            .state()
            .deflate(input, &mut out, Flush::Finish)
            .expect("reset state");
        assert_eq!(out[..p.produced], stream[..p.produced]);
        let label = format!("{format:?} c={c} {label}");
        rows.push((label, [row(p), (Status::Done, c, input.len())]));
    }

    let mut e = Encoder::new(format, level, cpu);
    let mut out = vec![0u8; c - 1];
    let p = e
        .state()
        .deflate(input, &mut out, Flush::Finish)
        .expect("reset state");
    let label = format!("{format:?} c={c} one byte short");
    rows.push((label, [row(p), (Status::NeedOutput, c - 1, input.len())]));
    let mut rest = vec![0u8; c + 1 - p.produced];
    let q = e
        .state()
        .deflate(&[], &mut rest, Flush::Finish)
        .expect("reset state");
    assert_eq!(
        rest[..q.produced],
        stream[p.produced..p.produced + q.produced]
    );
    let label = format!("{format:?} c={c} then the rest");
    rows.push((label, [row(q), (Status::Done, 1, 0)]));
    rows
}

fn check(level: Level, input: &[u8]) {
    let rows: Vec<_> = FORMATS
        .into_iter()
        .flat_map(|f| probes(f, level, input))
        .collect();
    for (label, [got, want]) in &rows {
        eprintln!("{label}: got {got:?}, want {want:?}");
    }
    for (label, [got, want]) in &rows {
        assert_eq!(got, want, "{label}");
    }
}

#[test]
fn stored_blocks() {
    check(Level::NONE, &text(300, 31));
}

#[test]
fn fixed_block() {
    check(Level::DEFAULT, b"hello, hello, hello world");
}

#[test]
fn dynamic_block() {
    check(Level::DEFAULT, &text(20000, 32));
}

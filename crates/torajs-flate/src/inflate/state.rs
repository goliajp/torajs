//! The resumable decoder: one stage per point where input or output can
//! run out. Bits are pulled one byte at a time, only when a stage needs
//! them, so a stage that returns early has consumed nothing it needs
//! again.

#![forbid(unsafe_code)]

use super::bits::{Bits, decode, mask};
use super::huffman;
use super::{Inflate, InflateError, Status, WINDOW, container, dynamic, fast};

pub(super) const UNSET: u8 = 0;
pub(super) const BLOCK: u8 = 1;
const STORED_LEN: u8 = 2;
const STORED_COPY: u8 = 3;
const DYN_HEADER: u8 = 4;
const DYN_PRECODE: u8 = 5;
const DYN_LENS: u8 = 6;
const CODES: u8 = 7;
const DIST: u8 = 8;
const MATCH: u8 = 9;
const BLOCKS_DONE: u8 = 10;
pub(super) const DONE: u8 = 11;

pub(super) fn stage_name(stage: u8) -> &'static str {
    match stage {
        UNSET => "unset",
        BLOCK => "block-header",
        STORED_LEN | STORED_COPY => "stored-block",
        DYN_HEADER | DYN_PRECODE | DYN_LENS => "dynamic-header",
        CODES | DIST | MATCH => "compressed-block",
        BLOCKS_DONE => "end-of-blocks",
        DONE => "done",
        s if container::is_header(s) => "header",
        s if container::is_trailer(s) => "trailer",
        _ => "invalid",
    }
}

pub(super) fn format_name(format: u8) -> &'static str {
    match format {
        container::RAW => "raw",
        container::ZLIB => "zlib",
        container::GZIP => "gzip",
        _ => "invalid",
    }
}

/// Copies up to `len` bytes of a match `dist` back into `out` at `op`,
/// reading from the window for the part before this call's output.
/// `dist` must be in `1..=op + whave`. Returns the bytes copied.
pub(super) fn copy_match(
    st: &Inflate,
    out: &mut [u8],
    op: usize,
    dist: usize,
    len: usize,
) -> usize {
    let n = len.min(out.len().saturating_sub(op));
    let mut i = 0;
    if dist > op {
        let back = dist - op;
        let k = back.min(n);
        let mut w = (st.wnext as usize + WINDOW - back) & (WINDOW - 1);
        for slot in out.iter_mut().skip(op).take(k) {
            *slot = st.window[w];
            w = (w + 1) & (WINDOW - 1);
        }
        i = k;
    }
    while i < n {
        let d = op + i;
        match d.checked_sub(dist).and_then(|s| out.get(s).copied()) {
            Some(v) => out[d] = v,
            None => break,
        }
        i += 1;
    }
    i
}

/// What to report when the input runs out mid-stream.
fn starved(finish: bool) -> Result<Status, InflateError> {
    if finish {
        Err(InflateError::UnexpectedEnd)
    } else {
        Ok(Status::NeedInput)
    }
}

pub(super) fn run(
    st: &mut Inflate,
    input: &[u8],
    out: &mut [u8],
    finish: bool,
) -> (usize, usize, Result<Status, InflateError>) {
    let cnt = st.bitcnt & 63;
    let mut b = Bits {
        input,
        pos: 0,
        buf: st.bitbuf & mask(cnt),
        cnt,
    };
    let mut op = 0;
    let mut summed = 0;
    let r = step(st, &mut b, out, &mut op, &mut summed, finish);
    if let Some(rest) = out.get(summed..op) {
        container::sum(st, rest);
    }
    st.bitbuf = b.buf;
    st.bitcnt = b.cnt;
    (b.pos, op, r)
}

macro_rules! need {
    ($b:expr, $n:expr, $finish:expr) => {
        if !$b.need($n) {
            return starved($finish);
        }
    };
}

fn step(
    st: &mut Inflate,
    b: &mut Bits<'_>,
    out: &mut [u8],
    op: &mut usize,
    summed: &mut usize,
    finish: bool,
) -> Result<Status, InflateError> {
    loop {
        match st.stage {
            BLOCK => {
                need!(b, 3, finish);
                let h = b.peek(3);
                b.consume(3);
                st.last = (h & 1) as u8;
                st.stage = match h >> 1 {
                    0 => {
                        b.consume(b.cnt & 7);
                        STORED_LEN
                    }
                    1 => {
                        dynamic::fixed_tables(st)?;
                        CODES
                    }
                    2 => DYN_HEADER,
                    _ => return Err(InflateError::InvalidBlockType),
                };
            }
            STORED_LEN => {
                need!(b, 32, finish);
                let v = b.peek(32);
                b.consume(32);
                if v & 0xffff != !(v >> 16) & 0xffff {
                    return Err(InflateError::StoredLengthMismatch);
                }
                st.length = v & 0xffff;
                st.stage = STORED_COPY;
            }
            STORED_COPY => {
                while st.length > 0 {
                    let room = out.len() - *op;
                    if room == 0 {
                        return Ok(Status::NeedOutput);
                    }
                    if b.cnt >= 8 {
                        out[*op] = b.peek(8) as u8;
                        b.consume(8);
                        *op += 1;
                        st.length -= 1;
                        continue;
                    }
                    let avail = b.input.len() - b.pos;
                    if avail == 0 {
                        return starved(finish);
                    }
                    let n = room.min(avail).min(st.length as usize);
                    out[*op..*op + n].copy_from_slice(&b.input[b.pos..b.pos + n]);
                    *op += n;
                    b.pos += n;
                    st.length -= n as u32;
                }
                st.stage = block_end(st);
            }
            DYN_HEADER => {
                need!(b, 14, finish);
                let h = b.peek(14);
                b.consume(14);
                st.nlen = (h & 31) + 257;
                st.ndist = ((h >> 5) & 31) + 1;
                st.nprecode = (h >> 10) + 4;
                if st.nlen > 286 || st.ndist > 30 {
                    return Err(InflateError::InvalidCodeCounts);
                }
                st.counter = 0;
                st.stage = DYN_PRECODE;
            }
            DYN_PRECODE => {
                if !dynamic::precode_lengths(st, b)? {
                    return starved(finish);
                }
                st.counter = 0;
                st.stage = DYN_LENS;
            }
            DYN_LENS => {
                if !dynamic::code_lengths(st, b)? {
                    return starved(finish);
                }
                st.stage = CODES;
            }
            CODES => {
                if codes(st, b, out, op)? {
                    continue;
                }
                return if *op == out.len() {
                    Ok(Status::NeedOutput)
                } else {
                    starved(finish)
                };
            }
            DIST => {
                let Some((e, n)) = decode(&st.dist, u32::from(st.dist_bits), b) else {
                    return starved(finish);
                };
                if huffman::kind(e) != huffman::BASE {
                    return Err(InflateError::InvalidSymbol);
                }
                let x = huffman::extra(e);
                need!(b, n + x, finish);
                b.consume(n);
                let dist = huffman::value(e) + b.peek(x);
                b.consume(x);
                if dist as usize > *op + st.whave as usize {
                    return Err(InflateError::DistanceTooFar);
                }
                st.distance = dist;
                st.stage = MATCH;
            }
            MATCH => {
                let n = copy_match(st, out, *op, st.distance as usize, st.length as usize);
                *op += n;
                st.length -= n as u32;
                if st.length > 0 {
                    return Ok(Status::NeedOutput);
                }
                st.stage = CODES;
            }
            BLOCKS_DONE => {
                if let Some(o) = out.get(..*op) {
                    container::sum(st, o);
                }
                *summed = *op;
                b.consume(b.cnt & 7);
                st.stage = if st.format == container::RAW {
                    DONE
                } else {
                    container::TRAILER
                };
            }
            DONE => {
                // the stream has ended: any input left over, or whole
                // bytes already pulled into the bit buffer, follow it
                if b.pos < b.input.len() || b.cnt >= 8 {
                    return Err(InflateError::TrailingData);
                }
                return Ok(Status::Done);
            }
            s if container::is_header(s) => {
                if !container::header(st, b)? {
                    return starved(finish);
                }
            }
            s if container::is_trailer(s) => {
                if !container::trailer(st, b)? {
                    return starved(finish);
                }
            }
            _ => return Err(InflateError::NotReset),
        }
    }
}

fn block_end(st: &Inflate) -> u8 {
    if st.last != 0 { BLOCKS_DONE } else { BLOCK }
}

/// Decodes literal/length codes until the block ends (`true`) or input
/// or output runs out (`false`).
fn codes(
    st: &mut Inflate,
    b: &mut Bits<'_>,
    out: &mut [u8],
    op: &mut usize,
) -> Result<bool, InflateError> {
    loop {
        if b.input.len() - b.pos >= fast::MIN_INPUT && out.len() - *op >= fast::MIN_OUTPUT {
            if fast::run(st, b, out, op)? {
                st.stage = block_end(st);
                return Ok(true);
            }
            continue;
        }
        let root = u32::from(st.litlen_bits);
        let Some((e, n)) = decode(&st.litlen, root, b) else {
            return Ok(false);
        };
        match huffman::kind(e) {
            // only codes that write output wait for room; end-of-block does not
            huffman::LIT | huffman::BASE if *op == out.len() => return Ok(false),
            huffman::LIT => {
                b.consume(n);
                out[*op] = huffman::value(e) as u8;
                *op += 1;
            }
            huffman::EOB => {
                b.consume(n);
                st.stage = block_end(st);
                return Ok(true);
            }
            huffman::BASE => {
                let x = huffman::extra(e);
                if !b.need(n + x) {
                    return Ok(false);
                }
                b.consume(n);
                st.length = huffman::value(e) + b.peek(x);
                b.consume(x);
                st.stage = DIST;
                return Ok(true);
            }
            _ => return Err(InflateError::InvalidSymbol),
        }
    }
}

//! The decode loop for the common case: at least 8 input bytes and
//! `MIN_OUTPUT` output bytes left. Each iteration refills the bit buffer
//! to at least 56 bits without branching, which covers the longest
//! literal/length code, its extra bits, the longest distance code and its
//! extra bits (15 + 5 + 15 + 13 = 48), and every match fits in the
//! output, so nothing has to be resumed mid-symbol.

#![forbid(unsafe_code)]

use super::bits::{Bits, mask, probe};
use super::huffman;
use super::state::copy_match;
use super::{Inflate, InflateError};

pub(super) const MIN_INPUT: usize = 8;
// a whole match plus the overrun of the last 8-byte copy
pub(super) const MIN_OUTPUT: usize = 258 + 8;

/// Runs until the block ends (`true`) or the input or output margin runs
/// out (`false`). On return, whole bytes left in the bit buffer are given
/// back to the input, so `b.cnt < 8`.
// out of line: inlined into the resumable decoder, its register
// allocation follows the other stages and the hot loop gets worse code
#[inline(never)]
pub(super) fn run(
    st: &Inflate,
    b: &mut Bits<'_>,
    out: &mut [u8],
    op: &mut usize,
) -> Result<bool, InflateError> {
    let r = body(st, b, out, op);
    let back = (b.cnt >> 3) as usize;
    b.pos -= back.min(b.pos);
    b.cnt &= 7;
    b.buf &= mask(b.cnt);
    r
}

fn body(
    st: &Inflate,
    b: &mut Bits<'_>,
    out: &mut [u8],
    op: &mut usize,
) -> Result<bool, InflateError> {
    let lroot = u32::from(st.litlen_bits);
    let droot = u32::from(st.dist_bits);
    let whave = st.whave as usize;
    let mut buf = b.buf;
    let mut cnt = b.cnt;
    let mut pos = b.pos;
    let mut o = *op;
    let r = loop {
        let Some(word) = b.input.get(pos..pos + 8) else {
            break Ok(false);
        };
        if out.len() - o < MIN_OUTPUT {
            break Ok(false);
        }
        let mut w = [0u8; 8];
        w.copy_from_slice(word);
        // bits above `cnt` are either zero or the same input bits again,
        // so OR-ing the next eight bytes in at `cnt` is consistent
        buf |= u64::from_le_bytes(w) << cnt;
        pos += ((63 - cnt) >> 3) as usize;
        cnt |= 56;

        let Some((e, n)) = probe(&st.litlen, lroot, buf, cnt) else {
            break Err(InflateError::InvalidSymbol);
        };
        buf >>= n;
        cnt -= n;
        match huffman::kind(e) {
            huffman::LIT => {
                out[o] = huffman::value(e) as u8;
                o += 1;
                continue;
            }
            huffman::EOB => break Ok(true),
            huffman::BASE => {}
            _ => break Err(InflateError::InvalidSymbol),
        }
        let x = huffman::extra(e);
        let len = (huffman::value(e) + (buf & mask(x)) as u32) as usize;
        buf >>= x;
        cnt -= x;

        let Some((e, n)) = probe(&st.dist, droot, buf, cnt) else {
            break Err(InflateError::InvalidSymbol);
        };
        if huffman::kind(e) != huffman::BASE {
            break Err(InflateError::InvalidSymbol);
        }
        buf >>= n;
        cnt -= n;
        let x = huffman::extra(e);
        let dist = (huffman::value(e) + (buf & mask(x)) as u32) as usize;
        buf >>= x;
        cnt -= x;

        if dist > o + whave {
            break Err(InflateError::DistanceTooFar);
        }
        if dist <= o && dist >= 8 {
            // 8-byte chunks may overlap the match's own output: each
            // chunk's source ends at or before the chunk's destination
            let end = o + len;
            let mut d = o;
            while d < end {
                out.copy_within(d - dist..d - dist + 8, d);
                d += 8;
            }
            o = end;
        } else {
            o += copy_match(st, out, o, dist, len);
        }
    };
    b.buf = buf;
    b.cnt = cnt;
    b.pos = pos;
    *op = o;
    r
}

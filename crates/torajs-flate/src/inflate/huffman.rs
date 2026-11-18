//! Canonical Huffman decode tables (RFC 1951 §3.2.2).
//!
//! A table is a root table indexed by the next `root` input bits (least
//! significant first, so codes are stored bit-reversed), followed by
//! subtables for codes longer than `root`. The construction follows
//! zlib's `inflate_table`, so the table sizes below are the bounds its
//! `enough` utility computes for complete codes.
//!
//! Entry layout (`u32`):
//! - bits 0..5: code bits consumed by this entry
//! - bits 5..8: kind
//! - bits 8..16: extra bits to read after the code (for `SUB`: the
//!   subtable's index bits)
//! - bits 16..32: literal byte, base value, or subtable offset

#![forbid(unsafe_code)]

use super::InflateError;

/// `enough 288 11 15`
pub(super) const LITLEN_ENOUGH: usize = 2342;
/// `enough 32 8 15`
pub(super) const DIST_ENOUGH: usize = 402;
/// `enough 19 7 7`
pub(super) const PRECODE_ENOUGH: usize = 128;

pub(super) const LITLEN_ROOT: u32 = 11;
pub(super) const DIST_ROOT: u32 = 8;
pub(super) const PRECODE_ROOT: u32 = 7;

pub(super) const LIT: u32 = 0;
pub(super) const BASE: u32 = 1;
pub(super) const EOB: u32 = 2;
pub(super) const SUB: u32 = 3;
pub(super) const BAD: u32 = 4;

const MAXBITS: usize = 15;

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Which alphabet a table decodes; decides what each symbol means.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Alphabet {
    LitLen,
    Dist,
    Precode,
}

const fn entry(value: u32, extra: u32, kind: u32, bits: u32) -> u32 {
    (value << 16) | (extra << 8) | (kind << 5) | bits
}

#[inline(always)]
pub(super) const fn bits(e: u32) -> u32 {
    e & 31
}

#[inline(always)]
pub(super) const fn kind(e: u32) -> u32 {
    (e >> 5) & 7
}

#[inline(always)]
pub(super) const fn extra(e: u32) -> u32 {
    (e >> 8) & 31
}

#[inline(always)]
pub(super) const fn value(e: u32) -> u32 {
    e >> 16
}

/// The entry at `i`, or a bad entry that consumes no more bits than are
/// ever buffered when `i` is out of range (only reachable from a state
/// this crate did not write).
#[inline(always)]
pub(super) fn at(table: &[u32], i: usize) -> u32 {
    match table.get(i) {
        Some(&e) => e,
        None => entry(0, 0, BAD, 1),
    }
}

fn symbol_entry(alphabet: Alphabet, sym: usize, bits: u32) -> u32 {
    match alphabet {
        Alphabet::Precode => entry(sym as u32, 0, LIT, bits),
        Alphabet::LitLen if sym < 256 => entry(sym as u32, 0, LIT, bits),
        Alphabet::LitLen if sym == 256 => entry(0, 0, EOB, bits),
        Alphabet::LitLen => match (LEN_BASE.get(sym - 257), LEN_EXTRA.get(sym - 257)) {
            (Some(&b), Some(&x)) => entry(u32::from(b), u32::from(x), BASE, bits),
            _ => entry(0, 0, BAD, bits),
        },
        Alphabet::Dist => match (DIST_BASE.get(sym), DIST_EXTRA.get(sym)) {
            (Some(&b), Some(&x)) => entry(u32::from(b), u32::from(x), BASE, bits),
            _ => entry(0, 0, BAD, bits),
        },
    }
}

fn put(table: &mut [u32], i: usize, e: u32) -> Result<(), InflateError> {
    match table.get_mut(i) {
        Some(slot) => {
            *slot = e;
            Ok(())
        }
        None => Err(InflateError::InvalidCodeLengths),
    }
}

/// Builds the table for the code lengths `lens` (at most 288 of them,
/// each 0..=15) and returns the root bits used. Over-subscribed codes and
/// incomplete ones are rejected, except that a lone code of length one
/// is accepted for literal/length and distance codes (RFC 1951 allows a
/// single distance code; zlib accepts the same shapes). A code with no
/// symbols at all yields a table whose every entry is bad.
pub(super) fn build(
    lens: &[u8],
    alphabet: Alphabet,
    table: &mut [u32],
    root: u32,
) -> Result<u32, InflateError> {
    let mut count = [0u16; MAXBITS + 1];
    for &l in lens {
        match count.get_mut(usize::from(l)) {
            Some(c) => *c += 1,
            None => return Err(InflateError::InvalidCodeLengths),
        }
    }
    let Some(max) = (1..=MAXBITS).rev().find(|&l| count[l] != 0) else {
        let bad = entry(0, 0, BAD, 1);
        put(table, 0, bad)?;
        put(table, 1, bad)?;
        return Ok(1);
    };
    let min = (1..=max).find(|&l| count[l] != 0).unwrap_or(max);
    let root = (root as usize).clamp(min, max);

    let mut left: i32 = 1;
    for &c in &count[1..] {
        left <<= 1;
        left -= i32::from(c);
        if left < 0 {
            return Err(InflateError::InvalidCodeLengths);
        }
    }
    if left > 0 && (alphabet == Alphabet::Precode || max != 1) {
        return Err(InflateError::InvalidCodeLengths);
    }

    let mut offs = [0u16; MAXBITS + 2];
    for l in 1..=MAXBITS {
        offs[l + 1] = offs[l] + count[l];
    }
    let mut work = [0u16; 288];
    for (sym, &l) in lens.iter().enumerate() {
        if l != 0 {
            let o = &mut offs[usize::from(l)];
            match work.get_mut(usize::from(*o)) {
                Some(w) => *w = sym as u16,
                None => return Err(InflateError::InvalidCodeLengths),
            }
            *o += 1;
        }
    }

    let mask = (1u32 << root) - 1;
    let mut used = 1usize << root;
    if used > table.len() {
        return Err(InflateError::InvalidCodeLengths);
    }
    let mut huff: u32 = 0;
    let mut sym = 0usize;
    let mut len = min;
    let mut next = 0usize;
    let mut curr = root;
    let mut drop = 0usize;
    let mut low = u32::MAX;
    loop {
        let s = usize::from(work[sym]);
        let here = symbol_entry(alphabet, s, (len - drop) as u32);
        let incr = 1u32 << (len - drop);
        let mut fill = 1u32 << curr;
        let size = fill as usize;
        loop {
            fill -= incr;
            put(table, next + ((huff >> drop) + fill) as usize, here)?;
            if fill == 0 {
                break;
            }
        }
        // advance the bit-reversed code
        let mut incr = 1u32 << (len - 1);
        while huff & incr != 0 {
            incr >>= 1;
        }
        huff = if incr != 0 {
            (huff & (incr - 1)) + incr
        } else {
            0
        };

        sym += 1;
        count[len] -= 1;
        if count[len] == 0 {
            if len == max {
                break;
            }
            len = usize::from(lens[usize::from(work[sym])]);
        }

        if len > root && (huff & mask) != low {
            if drop == 0 {
                drop = root;
            }
            next += size;
            curr = len - drop;
            let mut left: i32 = 1 << curr;
            while curr + drop < max {
                left -= i32::from(count[curr + drop]);
                if left <= 0 {
                    break;
                }
                curr += 1;
                left <<= 1;
            }
            used += 1 << curr;
            if used > table.len() {
                return Err(InflateError::InvalidCodeLengths);
            }
            low = huff & mask;
            put(
                table,
                low as usize,
                entry(next as u32, curr as u32, SUB, root as u32),
            )?;
        }
    }
    // a lone length-one code leaves the other half of its table empty
    if huff != 0 {
        put(
            table,
            next + (huff >> drop) as usize,
            entry(0, 0, BAD, (len - drop) as u32),
        )?;
    }
    Ok(root as u32)
}

/// Code lengths of the fixed literal/length code (RFC 1951 §3.2.6).
pub(super) fn fixed_litlen_lens(lens: &mut [u8; 288]) {
    for (i, l) in lens.iter_mut().enumerate() {
        *l = match i {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
}

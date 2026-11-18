//! Block code setup: the fixed code, and the code-length header of a
//! dynamic block (RFC 1951 §3.2.6, §3.2.7).

#![forbid(unsafe_code)]

use super::bits::{Bits, decode};
use super::huffman::{self, Alphabet};
use super::{Inflate, InflateError};

const PRECODE_ORDER: [u8; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Reads the code lengths of the code-length code and builds its table.
/// Returns `false` when the input runs out first.
pub(super) fn precode_lengths(st: &mut Inflate, b: &mut Bits<'_>) -> Result<bool, InflateError> {
    while st.counter < st.nprecode {
        if !b.need(3) {
            return Ok(false);
        }
        let i = usize::from(PRECODE_ORDER[st.counter as usize % 19]);
        st.lens[i] = b.peek(3) as u8;
        b.consume(3);
        st.counter += 1;
    }
    for &i in PRECODE_ORDER.iter().skip(st.nprecode as usize) {
        st.lens[usize::from(i)] = 0;
    }
    st.precode_bits = huffman::build(
        &st.lens[..19],
        Alphabet::Precode,
        &mut st.precode,
        huffman::PRECODE_ROOT,
    )? as u8;
    Ok(true)
}

pub(super) fn fixed_tables(st: &mut Inflate) -> Result<(), InflateError> {
    let mut lens = [0u8; 288];
    huffman::fixed_litlen_lens(&mut lens);
    st.litlen_bits = huffman::build(
        &lens,
        Alphabet::LitLen,
        &mut st.litlen,
        huffman::LITLEN_ROOT,
    )? as u8;
    st.dist_bits =
        huffman::build(&[5; 32], Alphabet::Dist, &mut st.dist, huffman::DIST_ROOT)? as u8;
    Ok(())
}

/// Reads the literal/length and distance code lengths of a dynamic
/// header and builds both tables. Returns `false` when the input runs
/// out first.
pub(super) fn code_lengths(st: &mut Inflate, b: &mut Bits<'_>) -> Result<bool, InflateError> {
    let total = (st.nlen + st.ndist) as usize;
    while (st.counter as usize) < total {
        let Some((e, n)) = decode(&st.precode, u32::from(st.precode_bits), b) else {
            return Ok(false);
        };
        if huffman::kind(e) != huffman::LIT {
            return Err(InflateError::InvalidCodeLengths);
        }
        let sym = huffman::value(e);
        let i = st.counter as usize;
        if sym < 16 {
            b.consume(n);
            st.lens[i] = sym as u8;
            st.counter += 1;
            continue;
        }
        let (x, base) = match sym {
            16 => (2, 3),
            17 => (3, 3),
            _ => (7, 11),
        };
        if !b.need(n + x) {
            return Ok(false);
        }
        b.consume(n);
        let rep = base + b.peek(x) as usize;
        b.consume(x);
        let v = if sym == 16 {
            match i.checked_sub(1) {
                Some(p) => st.lens[p],
                None => return Err(InflateError::InvalidCodeLengths),
            }
        } else {
            0
        };
        if i + rep > total {
            return Err(InflateError::InvalidCodeLengths);
        }
        st.lens[i..i + rep].fill(v);
        st.counter += rep as u32;
    }
    let nlen = st.nlen as usize;
    if st.lens[256] == 0 {
        return Err(InflateError::InvalidCodeLengths);
    }
    st.litlen_bits = huffman::build(
        &st.lens[..nlen],
        Alphabet::LitLen,
        &mut st.litlen,
        huffman::LITLEN_ROOT,
    )? as u8;
    st.dist_bits = huffman::build(
        &st.lens[nlen..total],
        Alphabet::Dist,
        &mut st.dist,
        huffman::DIST_ROOT,
    )? as u8;
    Ok(true)
}

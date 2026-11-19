//! Block output: the bit writer, the cost of each block form, and the
//! writing of stored, fixed-Huffman and dynamic-Huffman blocks and the
//! stream trailer (RFC 1951 §3.2.3 to §3.2.7).

#![forbid(unsafe_code)]

use super::huffman_build::{codes, lengths};
use super::{DONE, Deflate, GZIP, STORED, SYMS, ZLIB};

const LITLEN: usize = 286;
const DISTS: usize = 30;
const EOB: usize = 256;
const MAX_STORED: usize = 0xffff;

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; DISTS] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; DISTS] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
// the order code length code lengths are sent in (RFC 1951 §3.2.7)
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Length code (0 to 28) of each match length minus 3.
const LEN_CODE: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut code = 0;
    let mut l = 0;
    while l < 256 {
        while code < 28 && l + 3 >= LEN_BASE[code + 1] as usize {
            code += 1;
        }
        t[l] = code as u8;
        l += 1;
    }
    t
};

const FIXED_LIT_LENS: [u8; 288] = {
    let mut t = [8u8; 288];
    let mut i = 144;
    while i < 256 {
        t[i] = 9;
        i += 1;
    }
    while i < 280 {
        t[i] = 7;
        i += 1;
    }
    t
};
const FIXED_LIT_CODES: [u16; 288] = codes(&FIXED_LIT_LENS);
const FIXED_DIST_LENS: [u8; DISTS] = [5; DISTS];
const FIXED_DIST_CODES: [u16; DISTS] = codes(&FIXED_DIST_LENS);

/// Distance code (0 to 29) of a distance minus 1.
#[inline(always)]
fn dist_code(d0: usize) -> usize {
    if d0 < 4 {
        return d0;
    }
    let b = (usize::BITS - 1 - d0.leading_zeros()) as usize;
    (2 * b + ((d0 >> (b - 1)) & 1)).min(DISTS - 1)
}

/// Writes bits least significant first into the pending buffer.
struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
    bitbuf: u64,
    bitcnt: u32,
}

impl Writer<'_> {
    /// Appends the low `n` bits of `bits` (at most 32, no higher bits set).
    #[inline(always)]
    fn put(&mut self, bits: u32, n: u32) {
        self.bitbuf |= u64::from(bits) << self.bitcnt;
        self.bitcnt += n;
        // the low word is stored every time and kept once it is complete:
        // no branch on the bit count, which follows the data
        if let Some(d) = self.buf.get_mut(self.pos..self.pos + 4) {
            d.copy_from_slice(&(self.bitbuf as u32).to_le_bytes());
        }
        let full = self.bitcnt & 32;
        self.pos += (full / 8) as usize;
        self.bitbuf >>= full;
        self.bitcnt -= full;
    }

    /// Writes out every complete byte; fewer than 8 bits stay.
    fn whole_bytes(&mut self) {
        while self.bitcnt >= 8 {
            if let Some(d) = self.buf.get_mut(self.pos) {
                *d = self.bitbuf as u8;
            }
            self.pos += 1;
            self.bitbuf >>= 8;
            self.bitcnt -= 8;
        }
    }

    /// Pads with zero bits to a byte boundary and writes everything out.
    fn align(&mut self) {
        self.whole_bytes();
        if self.bitcnt > 0 {
            self.bitcnt = 8;
            self.whole_bytes();
        }
        self.bitbuf = 0;
        self.bitcnt = 0;
    }

    /// Copies bytes at a byte boundary.
    fn bytes(&mut self, src: &[u8]) {
        if let Some(d) = self.buf.get_mut(self.pos..self.pos + src.len()) {
            d.copy_from_slice(src);
        }
        self.pos += src.len();
    }
}

/// The symbols of one block.
#[derive(Clone, Copy)]
struct Syms<'a> {
    dist: &'a [u16],
    lc: &'a [u8],
}

/// One Huffman code: lengths and bit-reversed codes, indexed by symbol.
#[derive(Clone, Copy)]
struct Code<'a> {
    lens: &'a [u8],
    codes: &'a [u16],
}

impl Code<'_> {
    #[inline(always)]
    fn put(&self, w: &mut Writer<'_>, sym: usize) {
        let l = self.lens.get(sym).copied().unwrap_or(0);
        let c = self.codes.get(sym).copied().unwrap_or(0);
        w.put(u32::from(c), u32::from(l));
    }
}

/// Writes the block of the symbols tallied since the last block, then
/// on the last block the trailer. The block's raw bytes are
/// `block_start..strstart` of the window.
pub(super) fn flush(st: &mut Deflate, last: bool) {
    let n = (st.sym_count as usize).min(SYMS);
    let strstart = st.strstart as usize;
    let data = usize::try_from(st.block_start)
        .ok()
        .filter(|&b| b <= strstart)
        .and_then(|b| st.window.get(b..strstart));
    let trailer = trailer(st);
    let mut w = Writer {
        buf: &mut st.pending,
        pos: st.pend_end as usize,
        bitbuf: st.bitbuf,
        bitcnt: st.bitcnt & 31,
    };
    let syms = Syms {
        dist: st.sym_dist.get(..n).unwrap_or_default(),
        lc: st.sym_lc.get(..n).unwrap_or_default(),
    };
    match data {
        Some(d) if st.strategy == STORED => stored(&mut w, d, last),
        _ => compressed(&mut w, syms, data, last),
    }
    if last {
        w.align();
        w.bytes(&trailer.0[..trailer.1]);
    } else {
        w.whole_bytes();
    }
    debug_assert!(w.pos <= w.buf.len());
    st.pend_end = w.pos as u32;
    st.bitbuf = w.bitbuf;
    st.bitcnt = w.bitcnt;
    st.block_start = strstart as i32;
    st.sym_count = 0;
    if last {
        st.stage = DONE;
    }
}

fn trailer(st: &Deflate) -> ([u8; 8], usize) {
    let mut t = [0u8; 8];
    match st.format {
        ZLIB => {
            t[..4].copy_from_slice(&st.check.to_be_bytes());
            (t, 4)
        }
        GZIP => {
            t[..4].copy_from_slice(&st.check.to_le_bytes());
            t[4..].copy_from_slice(&st.total.to_le_bytes());
            (t, 8)
        }
        _ => (t, 0),
    }
}

/// Bits a run of stored blocks for `len` bytes takes when the writer
/// holds `bitcnt` bits.
fn stored_cost(len: usize, bitcnt: u32) -> u64 {
    let blocks = len.div_ceil(MAX_STORED).max(1) as u64;
    let first_pad = u64::from((8 - (bitcnt + 3) % 8) % 8);
    (blocks - 1) * (3 + 5 + 32) + 3 + first_pad + 32 + 8 * len as u64
}

fn stored(w: &mut Writer<'_>, data: &[u8], last: bool) {
    let mut rest = data;
    loop {
        let (chunk, tail) = rest.split_at(rest.len().min(MAX_STORED));
        w.put(u32::from(last && tail.is_empty()), 1);
        w.put(0, 2);
        w.align();
        let len = chunk.len() as u32;
        w.put(len, 16);
        w.put(!len & 0xffff, 16);
        w.bytes(chunk);
        if tail.is_empty() {
            return;
        }
        rest = tail;
    }
}

/// Bits the symbols take under the given lengths, extra bits included.
fn data_cost(lit: &[u32; LITLEN], dist: &[u32; DISTS], llen: &[u8], dlen: &[u8]) -> u64 {
    let mut bits = 0u64;
    for (i, (&f, &l)) in lit.iter().zip(llen).enumerate() {
        let extra = i.checked_sub(EOB + 1).map_or(0, |c| LEN_EXTRA[c % 29]);
        bits += u64::from(f) * u64::from(l + extra);
    }
    for ((&f, &l), &e) in dist.iter().zip(dlen).zip(&DIST_EXTRA) {
        bits += u64::from(f) * u64::from(l + e);
    }
    bits
}

/// Run-length codes of the code lengths (symbols 16, 17, 18 with their
/// extra bits). Returns the number of codes written to `out`.
fn run_lengths(lens: &[u8], out: &mut [(u8, u8); LITLEN + DISTS]) -> usize {
    let mut n = 0;
    let mut push = |s: u8, e: usize| {
        if let Some(slot) = out.get_mut(n) {
            *slot = (s, e as u8);
        }
        n += 1;
    };
    let mut i = 0;
    while let Some(&l) = lens.get(i) {
        let mut run = lens[i..].iter().take_while(|&&x| x == l).count();
        i += run;
        if l == 0 {
            while run >= 11 {
                let r = run.min(138);
                push(18, r - 11);
                run -= r;
            }
            if run >= 3 {
                push(17, run - 3);
                run = 0;
            }
        } else {
            push(l, 0);
            run -= 1;
            while run >= 3 {
                let r = run.min(6);
                push(16, r - 3);
                run -= r;
            }
        }
        for _ in 0..run {
            push(l, 0);
        }
    }
    n
}

fn last_used(lens: &[u8]) -> usize {
    lens.iter().rposition(|&l| l != 0).map_or(0, |p| p + 1)
}

/// Writes the symbols as a fixed or a dynamic block, or `data` as stored
/// blocks, whichever is shortest.
fn compressed(w: &mut Writer<'_>, syms: Syms<'_>, data: Option<&[u8]>, last: bool) {
    let mut lit = [0u32; LITLEN];
    let mut dist = [0u32; DISTS];
    lit[EOB] = 1;
    for (&d, &lc) in syms.dist.iter().zip(syms.lc) {
        if d == 0 {
            lit[usize::from(lc)] += 1;
        } else {
            lit[EOB + 1 + usize::from(LEN_CODE[usize::from(lc)])] += 1;
            dist[dist_code(usize::from(d) - 1)] += 1;
        }
    }
    let mut llen = [0u8; LITLEN];
    let mut dlen = [0u8; DISTS];
    lengths(&lit, 15, &mut llen);
    lengths(&dist, 15, &mut dlen);
    let hlit = last_used(&llen).max(EOB + 1);
    let hdist = last_used(&dlen).max(1);
    let mut all = [0u8; LITLEN + DISTS];
    all[..hlit].copy_from_slice(&llen[..hlit]);
    all[hlit..hlit + hdist].copy_from_slice(&dlen[..hdist]);
    let mut rle = [(0u8, 0u8); LITLEN + DISTS];
    let nrle = run_lengths(&all[..hlit + hdist], &mut rle).min(rle.len());
    let rle = &rle[..nrle];
    let mut pfreq = [0u32; 19];
    for &(s, _) in rle {
        pfreq[usize::from(s) % 19] += 1;
    }
    let mut plen = [0u8; 19];
    lengths(&pfreq, 7, &mut plen);
    let hclen = ORDER
        .iter()
        .rposition(|&k| plen[k] != 0)
        .map_or(0, |p| p + 1)
        .max(4);

    let rle_bits: u64 = rle
        .iter()
        .map(|&(s, _)| {
            let extra = match s {
                16 => 2,
                17 => 3,
                18 => 7,
                _ => 0,
            };
            u64::from(plen[usize::from(s) % 19]) + extra
        })
        .sum();
    let dynamic = 3 + 14 + 3 * hclen as u64 + rle_bits + data_cost(&lit, &dist, &llen, &dlen);
    let fixed = 3 + data_cost(&lit, &dist, &FIXED_LIT_LENS, &FIXED_DIST_LENS);
    if let Some(d) = data
        && stored_cost(d.len(), w.bitcnt) <= fixed.min(dynamic)
    {
        stored(w, d, last);
        return;
    }
    w.put(u32::from(last), 1);
    if fixed <= dynamic {
        w.put(1, 2);
        let l = Code {
            lens: &FIXED_LIT_LENS,
            codes: &FIXED_LIT_CODES,
        };
        let d = Code {
            lens: &FIXED_DIST_LENS,
            codes: &FIXED_DIST_CODES,
        };
        symbols(w, syms, l, d);
        return;
    }
    w.put(2, 2);
    w.put((hlit - 257) as u32, 5);
    w.put((hdist - 1) as u32, 5);
    w.put((hclen - 4) as u32, 4);
    for &k in &ORDER[..hclen] {
        w.put(u32::from(plen[k]), 3);
    }
    let pcodes = codes(&plen);
    let pre = Code {
        lens: &plen,
        codes: &pcodes,
    };
    for &(s, e) in rle {
        pre.put(w, usize::from(s));
        match s {
            16 => w.put(u32::from(e), 2),
            17 => w.put(u32::from(e), 3),
            18 => w.put(u32::from(e), 7),
            _ => {}
        }
    }
    let lcodes = codes(&llen);
    let dcodes = codes(&dlen);
    let l = Code {
        lens: &llen,
        codes: &lcodes,
    };
    let d = Code {
        lens: &dlen,
        codes: &dcodes,
    };
    symbols(w, syms, l, d);
}

fn symbols(w: &mut Writer<'_>, syms: Syms<'_>, lit: Code<'_>, dist: Code<'_>) {
    // each match length's code and extra bits as one write
    let mut lens = [(0u32, 0u32); 256];
    for (lc, slot) in lens.iter_mut().enumerate() {
        let c = usize::from(LEN_CODE[lc]);
        let sym = EOB + 1 + c;
        let l = u32::from(lit.lens.get(sym).copied().unwrap_or(0));
        let code = u32::from(lit.codes.get(sym).copied().unwrap_or(0));
        let extra = (lc - (usize::from(LEN_BASE[c % 29]) - 3)) as u32;
        *slot = (code | extra << l, l + u32::from(LEN_EXTRA[c % 29]));
    }
    for (&d, &lc) in syms.dist.iter().zip(syms.lc) {
        if d == 0 {
            lit.put(w, usize::from(lc));
            continue;
        }
        let (bits, n) = lens[usize::from(lc)];
        w.put(bits, n);
        let d0 = usize::from(d).wrapping_sub(1);
        let dc = dist_code(d0);
        let l = u32::from(dist.lens.get(dc).copied().unwrap_or(0));
        let code = u32::from(dist.codes.get(dc).copied().unwrap_or(0));
        let extra = d0.wrapping_sub(usize::from(DIST_BASE[dc]) - 1) as u32;
        w.put(code | extra << l, l + u32::from(DIST_EXTRA[dc]));
    }
    lit.put(w, EOB);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_and_distance_codes_cover_their_ranges() {
        for len in 3..=258usize {
            let c = usize::from(LEN_CODE[len - 3]);
            let base = usize::from(LEN_BASE[c]);
            assert!(len >= base && len - base < 1 << LEN_EXTRA[c], "len {len}");
            assert!(c == 28 || len != 258);
        }
        for dist in 1..=32768usize {
            let c = dist_code(dist - 1);
            let base = usize::from(DIST_BASE[c]);
            assert!(
                dist >= base && dist - base < 1 << DIST_EXTRA[c],
                "dist {dist}"
            );
        }
    }

    #[test]
    fn code_length_runs_expand_back() {
        let lens: [u8; 40] = [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 5, 5, 5, 5, 5, 5, 5, 3, 0, 0, 0, 7, 7, 1, 1, 1,
            1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2,
        ];
        let mut out = [(0u8, 0u8); LITLEN + DISTS];
        let n = run_lengths(&lens, &mut out);
        let mut back = std::vec::Vec::new();
        for &(s, e) in &out[..n] {
            match s {
                16 => {
                    let p = *back.last().unwrap();
                    back.extend(std::iter::repeat_n(p, usize::from(e) + 3));
                }
                17 => back.extend(std::iter::repeat_n(0, usize::from(e) + 3)),
                18 => back.extend(std::iter::repeat_n(0, usize::from(e) + 11)),
                l => back.push(l),
            }
        }
        assert_eq!(back, lens);
    }
}

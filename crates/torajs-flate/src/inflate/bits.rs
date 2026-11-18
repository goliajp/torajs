//! The bit reader and Huffman lookups shared by the resumable decoder
//! and the fast loop.

#![forbid(unsafe_code)]

use super::huffman;

#[inline(always)]
pub(super) const fn mask(n: u32) -> u64 {
    if n >= 64 { u64::MAX } else { (1u64 << n) - 1 }
}

/// The bit reader: `buf` holds `cnt` unread bits, least significant
/// first; `pos` is the next unread input byte.
pub(super) struct Bits<'a> {
    pub(super) input: &'a [u8],
    pub(super) pos: usize,
    pub(super) buf: u64,
    pub(super) cnt: u32,
}

impl Bits<'_> {
    /// Pulls one byte. `cnt` must be at most 56.
    #[inline]
    fn pull(&mut self) -> bool {
        match self.input.get(self.pos) {
            Some(&b) => {
                self.buf |= u64::from(b) << self.cnt;
                self.cnt += 8;
                self.pos += 1;
                true
            }
            None => false,
        }
    }

    /// Makes at least `n` (at most 56) bits available.
    pub(super) fn need(&mut self, n: u32) -> bool {
        while self.cnt < n {
            if !self.pull() {
                return false;
            }
        }
        true
    }

    #[inline(always)]
    pub(super) fn peek(&self, n: u32) -> u32 {
        (self.buf & mask(n)) as u32
    }

    #[inline(always)]
    pub(super) fn consume(&mut self, n: u32) {
        let n = n.min(self.cnt);
        self.buf = self.buf.checked_shr(n).unwrap_or(0);
        self.cnt -= n;
    }
}

/// The entry for the next code in `table` and the number of code bits it
/// spans, if the buffered bits determine it.
#[inline(always)]
pub(super) fn probe(table: &[u32], root: u32, buf: u64, cnt: u32) -> Option<(u32, u32)> {
    let e = huffman::at(table, (buf & mask(root)) as usize);
    if huffman::kind(e) != huffman::SUB {
        let n = huffman::bits(e);
        return (n <= cnt).then_some((e, n));
    }
    let i = huffman::value(e) as usize + ((buf >> root) & mask(huffman::extra(e))) as usize;
    let s = huffman::at(table, i);
    let n = root + huffman::bits(s);
    (cnt >= root && n <= cnt).then_some((s, n))
}

/// Like [`probe`], pulling bytes until the code is determined.
pub(super) fn decode(table: &[u32], root: u32, b: &mut Bits<'_>) -> Option<(u32, u32)> {
    loop {
        if let Some(r) = probe(table, root, b.buf, b.cnt) {
            return Some(r);
        }
        if b.cnt > 48 || !b.pull() {
            return None;
        }
    }
}

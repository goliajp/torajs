//! The byte-level side of the encoder state: the stream header, pending
//! output, copying input into the window with its checksum, and sliding
//! the window.

#![forbid(unsafe_code)]

use super::{Deflate, GZIP, WSIZE, ZLIB};
use crate::cpu::CpuFeatures;
use crate::{adler32, crc32};

impl Deflate {
    pub(super) fn write_header(&mut self) {
        let mut h = [0u8; 10];
        let n = match self.format {
            ZLIB => {
                // FLEVEL as zlib sets it; FCHECK makes the pair a multiple of 31
                let flevel: u16 = match self.level {
                    0 | 1 => 0,
                    2..=5 => 1,
                    6 => 2,
                    _ => 3,
                };
                let mut v = (0x78u16 << 8) | (flevel << 6);
                v += 31 - v % 31;
                h[..2].copy_from_slice(&v.to_be_bytes());
                2
            }
            GZIP => {
                let xfl = match self.level {
                    9 => 2,
                    0 | 1 => 4,
                    _ => 0,
                };
                // no flags, no modification time, operating system unknown
                h = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, xfl, 255];
                10
            }
            _ => 0,
        };
        self.pending[..n].copy_from_slice(&h[..n]);
        self.pend_start = 0;
        self.pend_end = n as u32;
    }

    /// Copies pending output into `out`; returns the bytes copied.
    pub(super) fn drain(&mut self, out: &mut [u8]) -> usize {
        let (s, e) = (self.pend_start as usize, self.pend_end as usize);
        let Some(src) = self.pending.get(s..e) else {
            self.pend_start = 0;
            self.pend_end = 0;
            return 0;
        };
        let n = src.len().min(out.len());
        out[..n].copy_from_slice(&src[..n]);
        self.pend_start += n as u32;
        if self.pend_start == self.pend_end {
            self.pend_start = 0;
            self.pend_end = 0;
        }
        n
    }

    /// Copies input into the window after the lookahead. Returns the
    /// bytes taken. The window always has room when the lookahead is
    /// short: the match finders slide it before the match position
    /// passes `WSIZE + MAX_DIST`.
    pub(super) fn fill(&mut self, input: &[u8]) -> usize {
        let mut used = 0;
        loop {
            let end = self.strstart as usize + self.lookahead as usize;
            let rest = input.get(used..).unwrap_or_default();
            let n = (2 * WSIZE).saturating_sub(end).min(rest.len());
            let Some(dst) = self.window.get_mut(end..end + n) else {
                return used;
            };
            if n == 0 {
                return used;
            }
            let src = &rest[..n];
            dst.copy_from_slice(src);
            self.sum(src);
            self.lookahead += n as u32;
            used += n;
        }
    }

    pub(super) fn sum(&mut self, data: &[u8]) {
        match self.format {
            ZLIB => self.check = adler32::update(self.check, data),
            GZIP => {
                self.check = crc32::update(CpuFeatures::from_bits(self.cpu), self.check, data);
                self.total = self.total.wrapping_add(data.len() as u32);
            }
            _ => {}
        }
    }

    /// Moves the upper half of the window down and rebases every
    /// position that refers into it.
    pub(super) fn slide(&mut self) {
        self.window.copy_within(WSIZE.., 0);
        let w = WSIZE as u32;
        self.strstart = self.strstart.saturating_sub(w);
        // a pending lazy match may start just below the slid half; the
        // distance is computed with the same wrapping arithmetic
        self.match_start = self.match_start.wrapping_sub(w);
        self.prev_match = self.prev_match.wrapping_sub(w);
        self.block_start = self.block_start.saturating_sub(WSIZE as i32);
        for v in self.head.iter_mut().chain(self.prev.iter_mut()) {
            *v = v.saturating_sub(WSIZE as u16);
        }
    }
}

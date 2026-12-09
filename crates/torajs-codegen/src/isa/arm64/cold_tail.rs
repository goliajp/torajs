//! What an inline site keeps off its hot path, placed after the
//! function's last block: the arm that hands the site to its kernel
//! call, so the common case falls through instead of jumping over it,
//! and the 8-byte constants the common case loads with one instruction
//! instead of building with up to four moves.

use super::enc::ldr_x_lit;
use super::rc_dec::Fix;
use super::{materialize_const_i64, write_u32};
use crate::reg::Gpr;
use crate::reloc::AsmReloc as Reloc;

/// A conditional branch, a CBZ and a literal load reach ±1 MiB.
const NEAR: i64 = 1 << 20;

/// The tail of one function's code, collected while its body is
/// emitted and placed by [`ColdTail::place`].
#[derive(Default)]
pub(super) struct ColdTail {
    /// Off for a body whose conditional branches take the long form:
    /// its sites keep their arms in place.
    on: bool,
    code: Vec<u8>,
    relocs: Vec<Reloc>,
    /// Body branches into an arm: (body offset, branch, tail offset).
    entries: Vec<(usize, Fix, usize)>,
    /// An arm's branch back: (tail offset, body offset).
    exits: Vec<(usize, usize)>,
    /// Body literal loads: (body offset, register, pool index).
    loads: Vec<(usize, Gpr, usize)>,
    pool: Vec<u64>,
}

impl ColdTail {
    pub(super) fn new(on: bool) -> ColdTail {
        ColdTail {
            on,
            ..ColdTail::default()
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// `value` into `dst` at the end of `bytes`: one load from the
    /// pool, or the moves when the tail is off.
    pub(super) fn const_x(&mut self, bytes: &mut Vec<u8>, dst: Gpr, value: u64) {
        if !self.on {
            materialize_const_i64(bytes, dst, value as i64);
            return;
        }
        let idx = match self.pool.iter().position(|&v| v == value) {
            Some(i) => i,
            None => {
                self.pool.push(value);
                self.pool.len() - 1
            }
        };
        self.loads.push((bytes.len(), dst, idx));
        write_u32(bytes, 0);
    }

    /// An arm that `from` (branches placed in the body) enter and that
    /// ends with a branch back to `back`, the body offset its site
    /// resumes at; `emit` writes the arm's code and relocations, each
    /// relocation offset counted in the code it is given.
    pub(super) fn arm(
        &mut self,
        from: Vec<(usize, Fix)>,
        back: usize,
        emit: impl FnOnce(&mut Vec<u8>, &mut Vec<Reloc>),
    ) {
        debug_assert!(self.on);
        let start = self.code.len();
        self.entries
            .extend(from.into_iter().map(|(at, fix)| (at, fix, start)));
        emit(&mut self.code, &mut self.relocs);
        self.exits.push((self.code.len(), back));
        write_u32(&mut self.code, 0);
    }

    /// The tail after `bytes`, every branch and load into it patched;
    /// `false` when one of them cannot reach.
    pub(super) fn place(self, bytes: &mut Vec<u8>, relocs: &mut Vec<Reloc>) -> bool {
        if self.code.is_empty() && self.pool.is_empty() {
            return true;
        }
        let base = bytes.len();
        bytes.extend_from_slice(&self.code);
        relocs.extend(self.relocs.into_iter().map(|mut r| {
            r.byte_offset += base as u32;
            r
        }));
        let mut fits = true;
        let mut put = |bytes: &mut Vec<u8>, at: usize, target: usize, word: &dyn Fn(i32) -> u32| {
            let off = target as i64 - at as i64;
            fits &= (-NEAR..NEAR).contains(&off);
            bytes[at..at + 4].copy_from_slice(&word(off as i32).to_le_bytes());
        };
        for (at, fix, arm) in self.entries {
            put(bytes, at, base + arm, &|off| fix.word(off));
        }
        for (at, back) in self.exits {
            put(bytes, base + at, back, &|off| Fix::B.word(off));
        }
        // the pool is read as whole words: 8-aligned, behind a UDF #0
        // pad no path reaches
        while !bytes.len().is_multiple_of(8) {
            write_u32(bytes, 0);
        }
        let pool_at = bytes.len();
        for v in &self.pool {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        for (at, dst, idx) in self.loads {
            put(bytes, at, pool_at + 8 * idx, &|off| ldr_x_lit(dst, off));
        }
        fits
    }
}

#[cfg(test)]
#[path = "cold_tail_tests.rs"]
mod tests;

//! `acc = acc + <short literal>` written into the accumulator's slack
//! at the call site: `Call(__torajs_str_append_lit, [acc, bits, meta])`
//! with both literal immediates constant.
//!
//! The kernel's in-place shortcut is a handful of loads, one or two
//! stores and a new length, but reaching it through a call costs more
//! than the work. The site keeps the one case that dominates a
//! growing string — a cell this reference alone holds, already grown
//! (so its capacity sits in the header), of the literal's width, with
//! room left — and hands everything else to the kernel unchanged.

use torajs_core::ssa::{FuncId, InstKind, Module, Operand};
use torajs_str::concat_lit::{LIT_META_LEN_MASK, LIT_META_LEN_SHIFT};
use torajs_str::layout::{STR_FLAG_HAS_CAPACITY, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1};

const APPEND_LIT_NAME: &str = "__torajs_str_append_lit";

/// The module's consuming short-literal append.
#[derive(Debug, Clone, Copy)]
pub struct StrAppendLit {
    pub(crate) func: FuncId,
}

/// What the site needs of the literal, decoded from its immediates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Lit {
    pub(crate) bits: u64,
    pub(crate) meta: u64,
    pub(crate) units: u32,
    pub(crate) latin1: bool,
    pub(crate) ascii: bool,
}

impl Lit {
    pub(crate) fn bytes(self) -> u32 {
        self.units << u32::from(!self.latin1)
    }

    /// The flags word a cell must carry, once an ASCII literal has
    /// masked the cell's own ASCII mark out of it: grown, of the
    /// literal's width, and nothing else — no `.rodata` literal, no
    /// view, no inline substring.
    pub(crate) fn expected_flags(self) -> u16 {
        STR_FLAG_HAS_CAPACITY | if self.latin1 { STR_FLAG_IS_LATIN1 } else { 0 }
    }
}

impl StrAppendLit {
    /// `None` leaves every append a plain call: a module that never
    /// declares the kernel, and `TORAJS_STR_APPEND_INLINE_OFF=1`
    /// (bisect gate).
    pub fn of_module(module: &Module) -> Option<StrAppendLit> {
        if std::env::var_os("TORAJS_STR_APPEND_INLINE_OFF").is_some_and(|v| v == "1") {
            return None;
        }
        let at = module
            .funcs
            .iter()
            .position(|f| f.name == APPEND_LIT_NAME)?;
        Some(StrAppendLit {
            func: FuncId(at as u32),
        })
    }

    /// The literal of a call [`crate::isa::arm64::str_append_emit::try_emit`] opens inline.
    pub(crate) fn literal(self, kind: &InstKind) -> Option<Lit> {
        let InstKind::Call(fid, args) = kind else {
            return None;
        };
        if *fid != self.func {
            return None;
        }
        let [
            Operand::Value(_),
            Operand::ConstI64(bits),
            Operand::ConstI64(meta),
        ] = args.as_slice()
        else {
            return None;
        };
        let (bits, meta) = (*bits as u64, *meta as u64);
        let flags = meta as u16;
        let lit = Lit {
            bits,
            meta,
            units: (meta >> LIT_META_LEN_SHIFT) as u32 & LIT_META_LEN_MASK,
            latin1: flags & STR_FLAG_IS_LATIN1 != 0,
            ascii: flags & STR_FLAG_IS_ASCII != 0,
        };
        (lit.units != 0 && lit.bytes() <= 8).then_some(lit)
    }
}

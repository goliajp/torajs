//! `__torajs_promise_then_simple(p, f, word)` and its `catch` twin
//! opened at the call site, for a source that is still pending.
//!
//! On a pending source with a plain handler (no closure env, no `any`
//! parameter) the kernel's whole work is a block off the thread
//! cache's row and a set of stores: the derived cell, fresh, with the
//! reaction parked in it, pushed onto the source's callback list
//! (`reaction::attach_plain_pending`). Nothing is queued and no handler
//! runs, so the stores are the whole observable effect. The site makes
//! them, each word once — the kernel writes the cell's fresh fields and
//! then the reaction over four of them. Everything else goes to the
//! call: a null source or handler, a settled source (whose reaction is
//! queued), an empty row.
//!
//! The derived cell's count is written as two: its own reference,
//! which the call answers, and the list's stake, which the kernel
//! takes with `rc_inc_cell` on the cell it has just made (count one,
//! no flags, so the inc is a plain +1).

use torajs_core::ssa::{FuncId, Inst, InstKind, Module, Operand};
use torajs_mmalloc::size_class::bucket_for;
use torajs_mmalloc::tlab::TLAB_ROW_STRIDE;
use torajs_promise::layout::{PROMISE_SIZE, RX_CATCH, RX_THEN};
use torajs_promise::then_box::PARAM_ANY_FLAG;

const THEN_NAMES: [(&str, u8); 2] = [
    ("__torajs_promise_then_simple", RX_THEN),
    ("__torajs_promise_catch_simple", RX_CATCH),
];

/// The module's plain-handler `then` / `catch` kernels.
#[derive(Debug, Clone, Copy)]
pub struct PromiseThen {
    funcs: [Option<FuncId>; 2],
    pub(crate) row_off: i32,
}

impl PromiseThen {
    /// `None` leaves every `then` a plain call: a module that declares
    /// neither kernel, a census compiler (whose allocator counters the
    /// row pop would bypass), a use-after-free detector compiler (whose
    /// rows stay empty), and `TORAJS_PROMISE_THEN_INLINE_OFF=1` (bisect
    /// gate).
    pub fn of_module(module: &Module) -> Option<PromiseThen> {
        if cfg!(torajs_census)
            || cfg!(torajs_uaf_detect)
            || std::env::var_os("TORAJS_PROMISE_THEN_INLINE_OFF").is_some_and(|v| v == "1")
        {
            return None;
        }
        let find = |(name, _): (&str, u8)| {
            module
                .funcs
                .iter()
                .position(|f| f.name == name)
                .map(|i| FuncId(i as u32))
        };
        let funcs = THEN_NAMES.map(find);
        let class = bucket_for(PROMISE_SIZE)?;
        (funcs.iter().any(Option::is_some)).then_some(PromiseThen {
            funcs,
            row_off: (class * TLAB_ROW_STRIDE) as i32,
        })
    }

    /// The reaction kind and the repr word of a call [`crate::isa::arm64::inline_sites::promise_then_emit::try_emit`]
    /// opens: a plain handler (no `any` parameter) on a source and a
    /// handler in registers or slots, with a result.
    pub(crate) fn site(self, inst: &Inst) -> Option<(u8, i64)> {
        let InstKind::Call(fid, args) = &inst.kind else {
            return None;
        };
        let at = self.funcs.iter().position(|f| *f == Some(*fid))?;
        match args.as_slice() {
            [
                Operand::Value(_),
                Operand::Value(_),
                Operand::ConstI64(word),
            ] if word & PARAM_ANY_FLAG == 0 && inst.result.is_some() => {
                Some((THEN_NAMES[at].1, *word))
            }
            _ => None,
        }
    }

    /// Whether [`crate::isa::arm64::inline_sites::promise_then_emit::try_emit`] opens the call `kind` inline.
    pub(crate) fn matches(self, kind: &InstKind) -> bool {
        let InstKind::Call(fid, args) = kind else {
            return false;
        };
        self.funcs.contains(&Some(*fid))
            && matches!(args.as_slice(),
                [Operand::Value(_), Operand::Value(_), Operand::ConstI64(w)] if w & PARAM_ANY_FLAG == 0)
    }
}

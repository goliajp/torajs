//! A string slot overwritten by a view on the stack, written over the
//! slot's old cell at the call site: `Call(__torajs_str_assign_view,
//! [old, view])`, the shape `last = parts[i].trim()` takes.
//!
//! The kernel's in-place case is a few header reads and a short copy;
//! through a call it also pays the call, the caller-saved registers
//! stored and reloaded around it, and the kernel's dispatch on width,
//! block size and copy length. The site keeps the case a loop that
//! keeps overwriting one slot with short fields meets — a Latin-1 cell
//! this reference alone holds, taken at the smallest pool class, a
//! Latin-1 view of another string, at most that class's payload — and
//! hands everything else to the kernel unchanged.
//!
//! Only a view the frame itself holds opens inline (the emitter asks
//! the allocator whether it has a stack slot): the immortal `undefined`
//! view is a static cell the kernel answers by identity, never a
//! frame's, so the inline arm never meets it.

use torajs_core::ssa::{FuncId, InstKind, Module, Operand};

pub(crate) const ASSIGN_VIEW_NAME: &str = "__torajs_str_assign_view";

/// The module's string-slot view store.
#[derive(Debug, Clone, Copy)]
pub struct StrAssignView {
    pub(crate) func: FuncId,
}

impl StrAssignView {
    /// `None` leaves every such store a plain call: a module that never
    /// declares the kernel, and `TORAJS_STR_APPEND_INLINE_OFF=1`
    /// (bisect gate, shared with the appends).
    pub fn of_module(module: &Module) -> Option<StrAssignView> {
        if std::env::var_os("TORAJS_STR_APPEND_INLINE_OFF").is_some_and(|v| v == "1") {
            return None;
        }
        let at = module
            .funcs
            .iter()
            .position(|f| f.name == ASSIGN_VIEW_NAME)?;
        Some(StrAssignView {
            func: FuncId(at as u32),
        })
    }

    /// Whether the call `kind` is one the emitter may open inline.
    pub(crate) fn matches(self, kind: &InstKind) -> bool {
        matches!(
            kind,
            InstKind::Call(fid, args)
                if fid.fid() == self.func
                    && matches!(args.as_slice(), [Operand::Value(_), Operand::Value(_)])
        )
    }
}

//! `__torajs_substr_drop(v)` opened at the call site.
//!
//! Most substring releases do nothing or decrement one count: a
//! borrowed view is marked static, an inline view on the stack only
//! releases its parent, and a parent or heap view still held elsewhere
//! just loses a count. Strings have no outgoing references, so a count
//! that stays above zero never needs the cycle buffer. Only the last
//! reference — which frees, or returns a view to its pool — makes the
//! call.

use torajs_core::ssa::{FuncId, InstKind, Module, Operand};

pub(crate) const SUBSTR_DROP_NAME: &str = "__torajs_substr_drop";

/// The module's substring release.
#[derive(Debug, Clone, Copy)]
pub struct SubstrDrop {
    func: FuncId,
}

impl SubstrDrop {
    /// `None` leaves every release a plain call: a module that never
    /// declares the kernel, and `TORAJS_SUBSTR_DROP_INLINE_OFF=1`
    /// (bisect gate).
    pub fn of_module(module: &Module) -> Option<SubstrDrop> {
        if std::env::var_os("TORAJS_SUBSTR_DROP_INLINE_OFF").is_some_and(|v| v == "1") {
            return None;
        }
        let at = module
            .funcs
            .iter()
            .position(|f| f.name == SUBSTR_DROP_NAME)?;
        Some(SubstrDrop {
            func: FuncId(at as u32),
        })
    }

    /// Whether `kind` is a release of a value [`crate::isa::arm64::substr_drop_emit::try_emit`] opens.
    pub(crate) fn matches(self, kind: &InstKind) -> bool {
        matches!(kind, InstKind::Call(fid, args)
            if fid.fid() == self.func && matches!(args.as_slice(), [Operand::Value(_)]))
    }
}

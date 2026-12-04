//! `acc = acc + view` written into the accumulator's slack at the call
//! site: `Call(__torajs_str_append_substr, [acc, view])`, the shape a
//! string builder takes when it appends a slice or a split part.
//!
//! The kernel's in-place case is a few header reads and a short copy;
//! through a call it also pays the call, the caller-saved registers
//! stored and reloaded around it, and the kernel's dispatch on width
//! and copy length. The site keeps the case that dominates a builder
//! loop — a Latin-1 cell this reference alone holds, already grown (its
//! capacity in the header), a Latin-1 view of another string, at most
//! 16 bytes, with room left — and hands everything else to the kernel
//! unchanged.

use torajs_abi::str::{SUBSTR_LEN_OFF, SUBSTR_OFFSET_OFF, SUBSTR_PARENT_OFF};
use torajs_core::ssa::{FuncId, InstKind, Module, Operand};

use crate::isa::arm64::slot::X_IMM12_MAX;

pub(crate) const APPEND_SUBSTR_NAME: &str = "__torajs_str_append_substr";

/// The largest frame offset at which a spilled view folds into the
/// field loads `[sp, #slot + field]`: past it the furthest field leaves
/// the scaled imm12's reach and the view's address takes an ADD.
pub(crate) const VIEW_REACH: u32 = X_IMM12_MAX - max_field_off();

const fn max_field_off() -> u32 {
    let (a, b, c) = (SUBSTR_PARENT_OFF, SUBSTR_LEN_OFF, SUBSTR_OFFSET_OFF);
    let ab = if a > b { a } else { b };
    (if ab > c { ab } else { c }) as u32
}

/// The module's consuming substring append.
#[derive(Debug, Clone, Copy)]
pub struct StrAppendSubstr {
    pub(crate) func: FuncId,
}

impl StrAppendSubstr {
    /// `None` leaves every substring append a plain call: a module that
    /// never declares the kernel, and `TORAJS_STR_APPEND_INLINE_OFF=1`
    /// (bisect gate, shared with the literal append).
    pub fn of_module(module: &Module) -> Option<StrAppendSubstr> {
        if std::env::var_os("TORAJS_STR_APPEND_INLINE_OFF").is_some_and(|v| v == "1") {
            return None;
        }
        let at = module
            .funcs
            .iter()
            .position(|f| f.name == APPEND_SUBSTR_NAME)?;
        Some(StrAppendSubstr {
            func: FuncId(at as u32),
        })
    }

    /// Whether [`crate::isa::arm64::inline_sites::str_append_substr_emit::try_emit`] opens the call `kind` inline.
    pub(crate) fn matches(self, kind: &InstKind) -> bool {
        matches!(
            kind,
            InstKind::Call(fid, args)
                if fid.fid() == self.func
                    && matches!(args.as_slice(), [Operand::Value(_), Operand::Value(_)])
        )
    }
}

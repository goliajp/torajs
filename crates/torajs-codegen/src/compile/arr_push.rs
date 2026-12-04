//! `__torajs_arr_push(arr, v)` opened at the call site.
//!
//! A push that lands in spare capacity of an extensible array with no
//! deque head is a slot store and a length bump; the call around it
//! cost more than that and made every value live across the site
//! spill. The site does that case inline and makes the plain call for
//! everything else: a locked receiver (which throws), a head to fold
//! back, a full buffer.

use torajs_core::ssa::{FuncId, InstKind, Module, Operand};

pub(crate) const PUSH_NAMES: [&str; 2] = ["__torajs_arr_push", "__torajs_arr_push_non_deque"];

/// The module's typed array push kernels.
#[derive(Debug, Clone, Copy)]
pub struct ArrPush {
    funcs: [Option<FuncId>; 2],
}

impl ArrPush {
    /// `None` leaves every push a plain call: a module that declares
    /// neither kernel, and `TORAJS_ARR_PUSH_INLINE_OFF=1` (bisect
    /// gate).
    pub fn of_module(module: &Module) -> Option<ArrPush> {
        if std::env::var_os("TORAJS_ARR_PUSH_INLINE_OFF").is_some_and(|v| v == "1") {
            return None;
        }
        let find = |name: &str| {
            module
                .funcs
                .iter()
                .position(|f| f.name == name)
                .map(|i| FuncId(i as u32))
        };
        let funcs = PUSH_NAMES.map(find);
        funcs
            .iter()
            .any(Option::is_some)
            .then_some(ArrPush { funcs })
    }

    /// Whether `kind` is a push [`crate::isa::arm64::arr_push_emit::try_emit`] opens.
    pub(crate) fn matches(self, kind: &InstKind) -> bool {
        matches!(kind, InstKind::Call(fid, args)
            if self.funcs.contains(&Some((*fid).fid()))
                && matches!(args.as_slice(), [Operand::Value(_), _]))
    }
}

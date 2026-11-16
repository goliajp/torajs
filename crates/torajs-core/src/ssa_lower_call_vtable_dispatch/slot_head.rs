//! The hidden slots a this-first method row takes right after its
//! receiver, as the vtable and sibling-class lanes insert them.

use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_terminal_headless::{pack_headless_argv, user_argc};

/// The count the source wrote and, for a row that reads argument
/// values, the buffer holding every one of them; both absent for a row
/// on its declared signature.
#[derive(Default)]
pub(crate) struct SlotHead {
    argc: Option<i64>,
    argv: Option<Operand>,
}

impl SlotHead {
    /// The slots `row` takes at this call. `args` / `ops` are the
    /// call's arguments as the source wrote them, before any pad or
    /// coerce reshapes them, and the first `recv` of them is the
    /// receiver, which neither the count nor the buffer holds.
    pub(crate) fn of(
        ctx: &mut LowerCtx<'_>,
        eid: ExprId,
        row: &str,
        (args, ops): (&[ExprId], &[Operand]),
        recv: usize,
    ) -> Self {
        if !ctx.ast.this_first_argc_fns.contains_key(row) {
            return Self::default();
        }
        let argc = user_argc(ctx, eid, args.len()).saturating_sub(recv) as i64;
        let argv = (ctx.ast.this_first_argv_fns.contains_key(row))
            .then(|| pack_headless_argv(ctx, eid, args, ops, recv).0);
        SlotHead {
            argc: Some(argc),
            argv,
        }
    }

    /// How many hidden slots `row` takes, read off the row alone, so a
    /// lane can align its arguments to the signature before it lowers
    /// any of them. Same rule as [`Self::of`], with nothing emitted.
    pub(crate) fn width_of(ctx: &LowerCtx<'_>, row: &str) -> usize {
        if !ctx.ast.this_first_argc_fns.contains_key(row) {
            return 0;
        }
        1 + usize::from(ctx.ast.this_first_argv_fns.contains_key(row))
    }

    /// How many signature slots sit between the receiver and the first
    /// user parameter.
    pub(crate) fn width(&self) -> usize {
        usize::from(self.argc.is_some()) + usize::from(self.argv.is_some())
    }

    /// Put the slots right after the receiver, `ops[0]`.
    pub(crate) fn insert(self, ops: &mut Vec<Operand>) {
        if let Some(buf) = self.argv {
            ops.insert(1, buf);
        }
        if let Some(n) = self.argc {
            ops.insert(1, Operand::ConstI64(n));
        }
    }
}

//! RFC 20260816-headless-argv-face — the head-less callee's
//! synthetic leading slots, split out of `ssa_lower_call_terminal`
//! when the argv packer pushed that file past the 500-line limit
//! (verbatim move).
//!
//! A head-less body (no `__env` / `__this` head) carries what the
//! env-first and this-first tiers carry behind their head param: the
//! H1 hidden I64 argc, and — since the argv face — the raw argv
//! pointer after it. Neither is visible in the AST arg list, so the
//! terminal shifts every sig-aligned read past them and prepends
//! their operands last. This module owns that whole channel: which
//! slots a callee wants, what count they describe, and how the
//! caller fills the pointer.

use crate::ast::ExprId;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

mod relay;
pub(crate) use relay::factory_relay_argv;
use relay::forwarded_argc;

/// The head-less callee's synthetic leading slots: the H1 hidden
/// argc, and — since RFC 20260816-headless-argv-face — the raw argv
/// pointer that follows it. Neither is visible in the AST arg list,
/// so both shift every sig-aligned read and both get prepended at
/// the very end of the emit.
#[derive(Clone, Copy)]
pub(crate) struct HeadlessSlots {
    pub(crate) argc: bool,
    pub(crate) argv: bool,
    /// Where the pair sits in the callee's signature — 0 for a
    /// head-less body, and for a this-first body the width of the
    /// head it declares (`__this` = 1 for a twin or a promoted
    /// declaration, `__this` + `__new_target` = 2 for a constructor;
    /// rotation 616 / 627).
    /// Also the number of leading AST arguments that are NOT user
    /// arguments, which is what `arguments` counts.
    pub(crate) at: usize,
}

impl HeadlessSlots {
    pub(crate) fn width(self) -> usize {
        usize::from(self.argc) + usize::from(self.argv)
    }

    /// Signature index of AST argument `i`.
    pub(crate) fn sig_at(self, i: usize) -> usize {
        if i < self.at { i } else { i + self.width() }
    }
}

pub(crate) fn headless_slots(ctx: &LowerCtx<'_>, eid: ExprId, callee: ExprId) -> HeadlessSlots {
    let name = if let Some(n) = ctx.call_retargets.get(&eid) {
        n.as_str()
    } else if let crate::ast::Expr::Ident(n) = ctx.ast.get_expr(callee) {
        n.as_str()
    } else {
        return HeadlessSlots {
            argc: false,
            argv: false,
            at: 0,
        };
    };
    // The this-first lane carries its slots right after the head
    // its declaration has: the argc on every admitted body, the argv
    // pointer only on one that reads argument values (rotation 650
    // split the tiers as the head-less face has them).
    if let Some(&head) = ctx.ast.this_first_argc_fns.get(name) {
        return HeadlessSlots {
            argc: true,
            argv: ctx.ast.this_first_argv_fns.contains_key(name),
            at: head,
        };
    }
    HeadlessSlots {
        argc: ctx.ast.headless_argc_fns.contains(name),
        argv: ctx.ast.headless_argv_fns.contains(name),
        at: 0,
    }
}

/// The count of arguments the SOURCE wrote at this call, which is
/// what `arguments` describes — `apply_default_args` may have
/// appended slots holding the callee's own declared defaults.
pub(crate) fn user_argc(ctx: &LowerCtx<'_>, eid: ExprId, lowered: usize) -> usize {
    ctx.ast
        .default_padded_argc
        .get(&eid)
        .copied()
        .unwrap_or(lowered)
}

/// RFC 20260816-headless-argv-face — box the call's argument
/// operands into a stack `AnyValue[]` and answer its pointer (the
/// value that rides the callee's synthetic `__torajs_argv` param)
/// with the number of slots it holds.
///
/// The slots are BORROWS, matching the boxed adapter's ledger: the
/// body's `__torajs_arguments_materialize` expansion incs every heap
/// cell it stores into the array, and each operand outlives the call
/// (owned temps release only after it). So nothing is inc'd here and
/// nothing needs releasing.
///
/// The buffer allocas in the entry block (mirroring `pack_any_argv`)
/// so a call inside a loop reuses one slab instead of growing the
/// frame per iteration.
pub(crate) fn pack_headless_argv(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    args: &[ExprId],
    ops: &[Operand],
    skip: usize,
) -> (Operand, usize) {
    // A ctor's leading `__this` / `__new_target` are not arguments
    // the program wrote — the buffer starts after them.
    let n = user_argc(ctx, eid, args.len())
        .min(ops.len())
        .saturating_sub(skip);
    let buf = ctx.f.append_inst(
        crate::ssa::BlockId(0),
        InstKind::AllocaBytes((n.max(1) * 8) as u64),
        Type::Ptr,
        Some("__hl_argv"),
    );
    for i in 0..n {
        let op = ops[skip + i];
        let slot = if ctx.operand_ty(&op) == Type::Any {
            op
        } else {
            ctx.box_to_any_from_expr(args[skip + i], op)
        };
        ctx.f.append_void(
            ctx.cur_block,
            InstKind::Store(slot, Operand::Value(buf), (i * 8) as u64),
        );
    }
    (Operand::Value(buf), n)
}

/// The argc of a call `apply_rest_args` packed: the fixed slots the
/// source filled plus the packed array's runtime length (see
/// `Ast::rest_packed_sites`). `argv` is the user-aligned operand
/// list, whose last operand IS that array. `None` for any other
/// call, which keeps the static count.
pub(crate) fn rest_packed_argc(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    argv: &[Operand],
    head: usize,
) -> Option<Operand> {
    // the fixed slots a site filled: the ones the source wrote, when
    // `apply_default_args` padded the rest from the callee's defaults,
    // and past a this-first site's head
    let packed = *ctx.ast.rest_packed_sites.get(&eid)?;
    let given = (ctx.ast.default_padded_argc.get(&eid))
        .map_or(packed, |&written| packed.min(written))
        .saturating_sub(head);
    let arr = *argv.last()?;
    let b = ctx.cur_block;
    let len = ctx.f.append_inst(
        b,
        InstKind::Load(Type::I64, arr, crate::ssa_lower::ARR_LEN_OFF),
        Type::I64,
        None,
    );
    let n = ctx.f.append_inst(
        b,
        InstKind::BinOp(
            crate::ssa::BinOp::Add,
            Operand::ConstI64(given as i64),
            Operand::Value(len),
        ),
        Type::I64,
        None,
    );
    Some(Operand::Value(n))
}

/// Move the synthetic leading slots into the user-aligned `argv`:
/// the argv pointer (when packed) and then the argc, so the pair
/// sits at `headless.at` in signature order. The count is the call's
/// argument-expression count, minus the trailing slots
/// `apply_default_args` materialized from the callee's declared
/// defaults (those are the callee's own values, not arguments the
/// program passed) — unless a relay's own runtime count or a
/// rest-packed site's runtime length names it instead.
pub(crate) fn insert_headless_slots(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    headless: HeadlessSlots,
    args: &[ExprId],
    argv: &mut Vec<Operand>,
    headless_argv: Option<(Operand, usize)>,
) {
    let packed = headless_argv.as_ref().map(|(_, n)| *n);
    // A rest-packed site's count is a runtime value (the packed
    // array's length) — read it off the user-aligned list before the
    // synthetic slots move in.
    let rest_argc = headless
        .argc
        .then(|| rest_packed_argc(ctx, eid, argv, headless.at))
        .flatten();
    if let Some((op, _)) = headless_argv {
        argv.insert(headless.at.min(argv.len()), op);
    }
    if headless.argc {
        let argc_op =
            forwarded_argc(ctx, callee, packed)
                .or(rest_argc)
                .unwrap_or(Operand::ConstI64(
                    user_argc(ctx, eid, args.len()).saturating_sub(headless.at) as i64,
                ));
        argv.insert(headless.at.min(argv.len()), argc_op);
    }
}

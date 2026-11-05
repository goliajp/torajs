//! `part + "<lit>"` on a split loop's variable, the literal one to
//! eight Latin-1 code units: the part goes to the kernel as the loop's
//! registers (the hoisted payload base, the per-part offset and length)
//! with the literal as immediates, so the fast arm never writes the
//! part out as a Substr for it (`split_var_view_reads_only` counts this
//! shape as a view read). The kernel reads the parent's width off its
//! header, so the slow arm's UTF-16 parts take the same call.
//! `torajs-egraph`'s frame pass moves a result that is only read into
//! the caller's frame, as it does for the Substr form.

use crate::ast::{Ast, BinOp as AstBinOp, Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

use super::{load_slot, view_of};

pub(crate) fn try_lower(
    ctx: &mut LowerCtx,
    op: AstBinOp,
    left: ExprId,
    right: ExprId,
) -> Option<Operand> {
    if !matches!(op, AstBinOp::Add) {
        return None;
    }
    let (bits, meta) = part_lit_immediates(ctx.ast, right)?;
    let view = view_of(ctx, left)?;
    let off = load_slot(ctx, view.off_slot);
    let len = load_slot(ctx, view.len_slot);
    let args = vec![
        Operand::Value(view.pbase),
        Operand::Value(off),
        Operand::Value(len),
        Operand::ConstI64(bits),
        Operand::ConstI64(meta),
    ];
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(ctx.intrinsics.split_part_concat_lit, args),
        Type::Str,
        None,
    );
    Some(Operand::Value(v))
}

/// The `(bits, meta)` immediates (`torajs-str`'s `concat_lit` layout) of
/// `eid` when it is a string literal a split loop's part is joined to
/// straight from the loop's registers: one to eight code units, all
/// Latin-1.
pub(crate) fn part_lit_immediates(ast: &Ast, eid: ExprId) -> Option<(i64, i64)> {
    use torajs_abi::str::{LIT_META_LEN_SHIFT, STR_FLAG_IS_ASCII, STR_FLAG_IS_LATIN1};
    let Expr::String(s) = ast.get_expr(eid) else {
        return None;
    };
    let (mut bits, mut n, mut ascii) = (0u64, 0u32, true);
    for u in s.code_units() {
        if n == 8 || u > 0xFF {
            return None;
        }
        bits |= u64::from(u) << (8 * n);
        ascii &= u < 0x80;
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let mut meta = u64::from(n) << LIT_META_LEN_SHIFT | u64::from(STR_FLAG_IS_LATIN1);
    if ascii {
        meta |= u64::from(STR_FLAG_IS_ASCII);
    }
    Some((bits as i64, meta as i64))
}

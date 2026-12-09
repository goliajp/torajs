//! The reads off a record binding: `m.index`, `m.input`, `m[k]`,
//! `m[k].length` and `parseInt(m[k], radix)`, each behind the array
//! lane's miss guard.

use crate::ast::ExprId;
use crate::ssa::{GlobalTarget, RuntimeStatic};
use crate::ssa::{IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;

use super::{ExecRecord, record_index, record_of};

/// `m.index` / `m.input` over a record binding, and `m[k].length`.
pub(crate) fn try_member(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    name: &str,
) -> Option<Operand> {
    if name == "length"
        && let Some((rec, m, k)) = record_index(ctx, obj)
    {
        emit_hit_guard(ctx, m);
        let (start, end) = load_span(ctx, rec, k);
        // `undefined.length` for a group that did not participate
        let missing = ctx.cmp(IPred::Slt, start, Operand::ConstI64(0));
        let fid = ctx.intrinsics.str_null_check;
        emit_cold_throw(ctx, missing, fid, |ctx| {
            let cell = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::StrUndefCell)),
                Type::Str,
                None,
            );
            Operand::Value(cell)
        });
        let len = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::BinOp(crate::ssa::BinOp::Sub, end, start),
            Type::I64,
            None,
        );
        return Some(Operand::Value(len));
    }
    let rec = record_of(ctx, obj)?;
    match name {
        "index" => {
            emit_hit_guard(ctx, obj);
            let v = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::Load(Type::I64, Operand::Value(rec.buf), 0),
                Type::I64,
                None,
            );
            Some(Operand::Value(v))
        }
        "input" => {
            emit_hit_guard(ctx, obj);
            let s = load_subject(ctx, rec);
            ctx.emit_rc_inc(s);
            ctx.owned_member_reads.insert(eid);
            Some(s)
        }
        _ => None,
    }
}

/// `m[k]` over a record binding, read as a value: a fresh string of
/// the group, or the Str `undefined` where it did not participate —
/// the same two values the array's element held.
pub(crate) fn try_index(ctx: &mut LowerCtx<'_>, eid: ExprId) -> Option<Operand> {
    let (rec, m, k) = record_index(ctx, eid)?;
    emit_hit_guard(ctx, m);
    let (start, end) = load_span(ctx, rec, k);
    let subject = load_subject(ctx, rec);
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.exec_record.str_group_span,
            vec![subject, start, end],
        ),
        Type::Str,
        None,
    );
    ctx.owned_member_reads.insert(eid);
    Some(Operand::Value(v))
}

/// `parseInt(m[k], radix)` over a record binding, from `lower_parse_int`
/// — which both spellings of the callee share, and which only gets the
/// call once the name is known to still mean the builtin (a module
/// writing the global never reaches it). The group is parsed in place
/// from the subject's span:
/// no Str is cut for it and none is dropped after. Order is the array
/// lane's: the read and its miss guard, the radix, the extra
/// arguments. A group that did not participate is the value
/// `undefined`, so the kernel parses the string `"undefined"` under
/// the radix given — NaN below radix 31, a number from there on.
pub(crate) fn try_parse_int(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let (rec, m, k) = record_index(ctx, args[0])?;
    emit_hit_guard(ctx, m);
    let (start, end) = load_span(ctx, rec, k);
    let subject = load_subject(ctx, rec);
    let radix_undef = args.len() >= 2
        && matches!(
            ctx.expr_types.get(&args[1]),
            Some(crate::check::Type::Undefined)
        );
    let r = if args.len() >= 2 && !radix_undef {
        let raw_r = ctx.lower_expr(args[1]);
        crate::ssa_lower_parse_int_radix::to_int32(ctx, args[1], raw_r)
    } else {
        Operand::ConstI64(0)
    };
    for &a in args.iter().skip(2) {
        let _ = ctx.lower_expr(a);
    }
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(
            ctx.intrinsics.exec_record.num_parse_int_span,
            vec![subject, start, end, r],
        ),
        Type::F64,
        None,
    );
    Some(Operand::Value(v))
}

fn load_span(ctx: &mut LowerCtx<'_>, rec: ExecRecord, k: u32) -> (Operand, Operand) {
    let at = |ctx: &mut LowerCtx<'_>, off: u64| {
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Load(Type::I64, Operand::Value(rec.buf), off),
            Type::I64,
            None,
        );
        Operand::Value(v)
    };
    let base = 16 * u64::from(k);
    (at(ctx, base), at(ctx, base + 8))
}

fn load_subject(ctx: &mut LowerCtx<'_>, rec: ExecRecord) -> Operand {
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Str, Operand::Value(rec.subject_slot), 0),
        Type::Str,
        None,
    );
    Operand::Value(v)
}

/// The array lane's null guard for a read through `m`: a miss raises
/// the TypeError `null[0]` does, whatever the checker narrowed.
fn emit_hit_guard(ctx: &mut LowerCtx<'_>, m: ExprId) {
    let hit = ctx.lower_expr(m);
    let miss = ctx.cmp(IPred::Eq, hit, Operand::ConstI64(0));
    let fid = ctx.intrinsics.arr_null_check;
    emit_cold_throw(ctx, miss, fid, |_| Operand::ConstPtrNull);
}

/// When `cond`, call the guard kernel `fid` on `arg` — which records
/// the throw — and propagate it; the hot path branches around.
fn emit_cold_throw(
    ctx: &mut LowerCtx<'_>,
    cond: Operand,
    fid: crate::ssa::Kernel,
    arg: impl FnOnce(&mut LowerCtx<'_>) -> Operand,
) {
    let cold = ctx.f.add_block();
    let cont = ctx.f.add_block();
    let cur = ctx.cur_block;
    ctx.f.set_term(
        cur,
        Terminator::CondBr {
            cond,
            then_blk: cold,
            else_blk: cont,
        },
    );
    ctx.cur_block = cold;
    let arg = arg(ctx);
    ctx.f
        .append_void(ctx.cur_block, InstKind::call(fid, vec![arg]));
    ctx.check_kernel();
    let end = ctx.cur_block;
    ctx.f.set_term(end, Terminator::Br(cont));
    ctx.cur_block = cont;
}

//! The run-time split of a direct call that the checker retargeted to
//! a clone taking a `string`, `number`, `boolean` or `bigint` parameter
//! as `any`.
//!
//! The clone binds whatever the caller passed (§10.2.1.3), so `null`
//! stays `null` and `"5"` stays a string in the body. Most such
//! arguments are of the parameter's kind at run time, though, and then
//! the typed body takes them unchanged: each widened argument is tested
//! inline; when all of them pass the call goes to the original function
//! with the arguments in the typed slot's form, otherwise to the clone
//! as passed. Typed callers never reach this split.
//!
//! The tests per slot of the original:
//! - `Str`: a heap cell tagged `Str` that is not a substring view,
//!   borrowed as it is. An inline short string goes to the clone: the
//!   typed body would need a heap copy of it, which costs more than the
//!   clone's any-lane reads.
//! - `F64`: a number encoding (`any_is_number`), decoded.
//! - `I64` (a `number` the width analysis proved integral): the int32
//!   encoding, read as its integer.
//! - `Bool`: one of the two boolean encodings, read as its low bit.
//! - `BigInt`: a heap cell tagged `BigInt`, borrowed as it is.

use torajs_abi::nanbox::VALUE_FALSE;

use crate::ast::ExprId;
use crate::ssa::{BinOp, BlockId, FuncId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_anyv_inline::{bin, branch, cmp_zero, emit_bits, emit_is_cell, inst};

/// The substring-view bit of a Str cell's header flags.
const SUBSTR_VIEW: i64 = torajs_abi::str::FLAG_SUBSTR_VIEW as i64;

/// The two faces of a split call.
pub(crate) struct Split {
    orig: FuncId,
    /// Signature positions the clone widened to `any`, with the
    /// original's slot type there.
    slots: Vec<(usize, Type)>,
    /// The typed answer is boxed: the clone answers `any`.
    box_ret: bool,
}

/// Emit the split of call `eid` for `argv` (already aligned to the
/// retargeted `clone`'s signature) and answer the joined result in
/// `clone`'s return type. `None`, with nothing emitted, when the call
/// was not retargeted to an any-widened clone, or `clone` is not its
/// original with some scalar parameters widened to `any` and the same
/// return face.
pub(crate) fn emit(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    clone: FuncId,
    argv: &[Operand],
) -> Option<Operand> {
    let split = split_slots(ctx, eid, clone, argv.len())?;
    let orig = split.orig;
    let typed = |ctx: &mut LowerCtx<'_>, a| super::emit_direct_call(ctx, orig, a);
    let wide = |ctx: &mut LowerCtx<'_>, a| super::emit_direct_call(ctx, clone, a);
    Some(emit_with(ctx, &split, clone, argv, (typed, wide)))
}

/// The split `split` of a call whose clone is `clone`, the typed face
/// emitted by `typed` (handed the arguments in the typed slots' form)
/// and the widened one by `wide` (handed `argv` as passed): a call
/// through a vtable slot reaches each face its own way.
pub(crate) fn emit_with(
    ctx: &mut LowerCtx<'_>,
    split: &Split,
    clone: FuncId,
    argv: &[Operand],
    (typed, wide): (
        impl FnOnce(&mut LowerCtx<'_>, Vec<Operand>) -> Operand,
        impl FnOnce(&mut LowerCtx<'_>, Vec<Operand>) -> Operand,
    ),
) -> Operand {
    let rt = ctx.f_ret_type_hint(clone);
    let slot = (rt != Type::Void).then(|| ctx.alloca_in_entry(rt, None));
    let wide_blk = ctx.f.add_block();
    let join = ctx.f.add_block();
    let mut narrow_argv = argv.to_vec();
    for &(p, ty) in &split.slots {
        let v = match ty {
            Type::Str => emit_cell_test(ctx, &argv[p], wide_blk, Type::Str, SUBSTR_VIEW),
            Type::BigInt => emit_cell_test(ctx, &argv[p], wide_blk, Type::BigInt, 0),
            Type::F64 => emit_number_test(ctx, argv[p], wide_blk),
            Type::I64 => emit_int32_test(ctx, argv[p], wide_blk),
            Type::Bool => emit_bool_test(ctx, &argv[p], wide_blk),
            _ => unreachable!("split_slots keeps only Str / F64 / I64 / Bool / BigInt slots"),
        };
        narrow_argv[p] = Operand::Value(v);
    }
    let typed = typed(ctx, narrow_argv);
    let typed = if split.box_ret {
        ctx.box_to_any(typed)
    } else {
        typed
    };
    store(ctx, slot, typed);
    ctx.f.set_term(ctx.cur_block, Terminator::Br(join));
    ctx.cur_block = wide_blk;
    let any = wide(ctx, argv.to_vec());
    store(ctx, slot, any);
    ctx.f.set_term(ctx.cur_block, Terminator::Br(join));
    ctx.cur_block = join;
    match slot {
        Some(s) => {
            let load = InstKind::Load(rt, Operand::Value(s), 0);
            Operand::Value(ctx.f.append_inst(join, load, rt, None))
        }
        None => Operand::ConstPtrNull,
    }
}

/// Leave for `wide_blk` unless `av` is a heap cell tagged as `ty`'s
/// family with none of the header flags `flags` set; answer the cell as
/// a borrowed `ty` in the block that continues.
fn emit_cell_test(
    ctx: &mut LowerCtx<'_>,
    av: &Operand,
    wide_blk: BlockId,
    ty: Type,
    flags: i64,
) -> ValueId {
    let tag = match ty {
        Type::Str => torajs_abi::Tag::Str,
        Type::BigInt => torajs_abi::Tag::BigInt,
        _ => unreachable!("a cell test serves a Str or BigInt slot"),
    };
    let hdr_blk = ctx.f.add_block();
    let next = ctx.f.add_block();
    let bits = emit_bits(ctx, av);
    let is_cell = emit_is_cell(ctx, bits);
    branch(ctx, is_cell, hdr_blk, wide_blk);
    // bytes 4..8 of the cell: type_tag u16 | flags u16
    ctx.cur_block = hdr_blk;
    let p = inst(ctx, InstKind::IntToPtr(Operand::Value(bits)), Type::Ptr);
    let word = inst(
        ctx,
        InstKind::Load(Type::I64, Operand::Value(p), 4),
        Type::I64,
    );
    let mask = 0xFFFF | flags << 16;
    let probe = inst(
        ctx,
        bin(BinOp::And, word, Operand::ConstI64(mask)),
        Type::I64,
    );
    let tag = Operand::ConstI64(tag as i64);
    let is_tag = inst(
        ctx,
        InstKind::ICmp(IPred::Eq, Operand::Value(probe), tag),
        Type::Bool,
    );
    branch(ctx, is_tag, next, wide_blk);
    ctx.cur_block = next;
    inst(ctx, InstKind::IntToPtr(Operand::Value(bits)), ty)
}

/// Leave for `wide_blk` unless `av` encodes a number; answer it as an
/// F64 in the block that continues.
fn emit_number_test(ctx: &mut LowerCtx<'_>, av: Operand, wide_blk: BlockId) -> ValueId {
    let next = ctx.f.add_block();
    let is_num = inst(ctx, InstKind::AnyIsNumber(av), Type::Bool);
    branch(ctx, is_num, next, wide_blk);
    ctx.cur_block = next;
    let is_int = inst(ctx, InstKind::AnyIsInt32(av), Type::Bool);
    inst(
        ctx,
        InstKind::AnyToF64(av, Operand::Value(is_int)),
        Type::F64,
    )
}

/// Leave for `wide_blk` unless `av` is the int32 encoding; answer its
/// integer as an I64 in the block that continues.
fn emit_int32_test(ctx: &mut LowerCtx<'_>, av: Operand, wide_blk: BlockId) -> ValueId {
    let next = ctx.f.add_block();
    let is_int = inst(ctx, InstKind::AnyIsInt32(av), Type::Bool);
    branch(ctx, is_int, next, wide_blk);
    ctx.cur_block = next;
    inst(ctx, InstKind::AnyToInt32(av), Type::I64)
}

/// Leave for `wide_blk` unless `av` is `true` or `false`; answer it as
/// a Bool in the block that continues. The two encodings differ only
/// in the low bit.
fn emit_bool_test(ctx: &mut LowerCtx<'_>, av: &Operand, wide_blk: BlockId) -> ValueId {
    let next = ctx.f.add_block();
    let bits = emit_bits(ctx, av);
    let kind = inst(ctx, bin(BinOp::And, bits, Operand::ConstI64(!1)), Type::I64);
    let is_bool = inst(
        ctx,
        InstKind::ICmp(
            IPred::Eq,
            Operand::Value(kind),
            Operand::ConstI64(VALUE_FALSE as i64),
        ),
        Type::Bool,
    );
    branch(ctx, is_bool, next, wide_blk);
    ctx.cur_block = next;
    let low = inst(ctx, bin(BinOp::And, bits, Operand::ConstI64(1)), Type::I64);
    inst(ctx, cmp_zero(IPred::Ne, low), Type::Bool)
}

/// The split of call `eid`, when its retarget `clone` is the any-widen
/// clone of a lowered original that differs only in scalar slots the
/// clone takes as `any`. The any-widen lane names its clone
/// `<callee>$$anyw<slots>`; any other retarget (a generic instance,
/// whose original is never lowered) has no typed body to split to.
pub(crate) fn split_slots(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    clone: FuncId,
    argc: usize,
) -> Option<Split> {
    let (base, _) = ctx.call_retargets.get(&eid)?.rsplit_once("$$anyw")?;
    let orig = *ctx.fn_table.get(base)?;
    let wide = &ctx.fn_sigs[ctx.fn_sig_ids.get(&clone)?.0 as usize].0;
    let narrow = &ctx.fn_sigs[ctx.fn_sig_ids.get(&orig)?.0 as usize].0;
    if clone == orig || wide.len() != narrow.len() || wide.len() != argc {
        return None;
    }
    let mut slots = Vec::new();
    for (p, (w, n)) in wide.iter().zip(narrow).enumerate() {
        match (w, n) {
            (Type::Any, Type::Str | Type::F64 | Type::I64 | Type::Bool | Type::BigInt) => {
                slots.push((p, *n))
            }
            _ if w == n => {}
            _ => return None,
        }
    }
    let (rt, ro) = (ctx.f_ret_type_hint(clone), ctx.f_ret_type_hint(orig));
    let box_ret = match (rt, ro) {
        _ if rt == ro => false,
        (Type::Any, r) if boxes(r) => true,
        _ => return None,
    };
    (!slots.is_empty()).then_some(Split {
        orig,
        slots,
        box_ret,
    })
}

/// Whether the typed answer of the original, of type `t`, has a box
/// (`LowerCtx::box_to_any`): a scalar, a string or a heap value. A
/// function pointer has none, so such a call takes the clone whole.
fn boxes(t: Type) -> bool {
    matches!(
        t,
        Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Str | Type::Substr | Type::Ptr
    ) || t.is_refcounted()
}

fn store(ctx: &mut LowerCtx<'_>, slot: Option<ValueId>, v: Operand) {
    if let Some(s) = slot {
        ctx.f
            .append_void(ctx.cur_block, InstKind::Store(v, Operand::Value(s), 0));
    }
}

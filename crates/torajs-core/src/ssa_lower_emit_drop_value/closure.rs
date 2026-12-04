//! The closure drop, split out of `ssa_lower_emit_drop_value`.

use super::*;

use crate::ssa::{BlockId, FuncId, Module, ValueId};

/// The header flags a plain closure cell carries none of.
const LOW_FLAGS: u16 = torajs_abi::FLAG_SUBCLASSED
    | torajs_abi::FLAG_CLOSURE_NS_STATIC
    | torajs_abi::FLAG_STATIC_LITERAL;

/// The tag and the low three flag bits, the word a plain closure's
/// header matches with `Tag::Closure` and no flag.
const PLAIN_MASK: i32 = 0xFFFF | ((LOW_FLAGS as i32) << 16);

const CLOSURE_TAG: i32 = torajs_abi::Tag::Closure as i32;

const STATIC_BIT: i32 = (torajs_abi::FLAG_STATIC_LITERAL as i32) << 16;

/// The kernels that hand an `any` value on into a function slot as it
/// is: the store check and the function-typed return's coercion.
const ADMITS: [&str; 2] = [
    crate::ssa_lower_intrinsics_any_cast::CHECK_FN,
    "__torajs_anyv_to_callable_cell",
];

/// `Type::Closure` drop — rc-gated release: dec the env header's
/// refcount inline and only on hit-zero load the synthesized drop fn
/// ptr from `CLOSURE_DROP_FN_OFF` and indirect-call it. Mirrors
/// `__torajs_value_drop_heap`'s `Tag::Closure` arm — the synthesized
/// `__env_drop_*` body carries no rc gate of its own, so the dec gate
/// lives at every release site.
///
/// RFC 20260705 chunk 553 — the pre-553 direct finalizer call assumed
/// typed sites own the env's single reference. A closure passed
/// through a `__cls` param and returned (`keep(f) { return f }`)
/// legitimately carries rc > 1 (the return retain + the caller's arg
/// temp); the unconditional finalize freed the shared env from under
/// the live binding and the next alloc aliased it.
///
/// Chunk 738 — NULL guard mirrors `emit_drop_obj`: a nullable
/// closure slot (`let h: (() => T) | null`) legitimately holds the
/// in-band null sentinel; the reassign drop-old and scope-close
/// paths must not rc-dec through it. RFC 20260710 C2b upgraded the
/// guard to nullish (NULL or the generic undefined cell).
pub(super) fn emit_drop_closure(ctx: &mut LowerCtx, val: Operand) {
    ctx.scans.closure_releases.set(true);
    let flags_blk = ctx.f.add_block();
    let dec_blk = ctx.f.add_block();
    let skip = ctx.f.add_block();
    let skip_check = nullish_skip_cond(ctx, &val);
    cond_br(ctx, skip_check, skip, flags_blk);
    // An immortal static cell (ns-static / reified builtin-method —
    // FLAG_STATIC_LITERAL) skips the whole dec: its drop_fn slot is
    // 0, so letting the inline dec reach 0 jumps to address zero
    // (`Object.getPrototypeOf(Math.max)` crashed exactly there — the
    // non-ident arg's temp release was the first consumer to inline-
    // drop one of these cells). Header +4 packs tag:u16 | flags:u16.
    //
    // A function slot also holds the callables that are not closure
    // cells (a Proxy over a function, a class object, stored as they
    // are), which have no drop fn slot: one test of the tag and the
    // low three flag bits together keeps a plain closure on the inline
    // dec, and sends any other cell to the drop its own tag picks,
    // which also registers it as a cycle candidate when it survives.
    // The two bits below the static one (a subclass instance, a
    // namespace-static method) join the mask so it is one contiguous
    // run, an immediate operand; such a closure takes the generic
    // drop, which knows both. A program no such callable can reach a
    // function slot in gets the static-bit test back
    // ([`settle_releases`]).
    ctx.cur_block = flags_blk;
    let tag_flags = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I32, val, 4),
        Type::I32,
        None,
    );
    let plain = masked_cmp(ctx, tag_flags, PLAIN_MASK, IPred::Eq, CLOSURE_TAG);
    let other_blk = ctx.f.add_block();
    cond_br(ctx, plain, dec_blk, other_blk);
    ctx.cur_block = dec_blk;
    let (drop_blk, after) = emit_dec_test(ctx, val);
    // a static closure cell is immortal; every other cell here is not
    // a closure at all
    ctx.cur_block = other_blk;
    let is_static = masked_cmp(ctx, tag_flags, STATIC_BIT, IPred::Ne, 0);
    let generic_blk = ctx.f.add_block();
    cond_br(ctx, is_static, skip, generic_blk);
    ctx.cur_block = generic_blk;
    let generic = ctx.intrinsics.value_drop_heap;
    ctx.f
        .append_void(ctx.cur_block, InstKind::call(generic, vec![val]));
    ctx.f.set_term(ctx.cur_block, Terminator::Br(after));
    ctx.cur_block = drop_blk;
    emit_drop_fn_call(ctx, val, after);
    ctx.f.set_term(skip, Terminator::Br(after));
    ctx.cur_block = after;
}

fn cond_br(ctx: &mut LowerCtx, cond: Operand, then_blk: BlockId, else_blk: BlockId) {
    let term = Terminator::CondBr {
        cond,
        then_blk,
        else_blk,
    };
    ctx.f.set_term(ctx.cur_block, term);
}

/// `(word & mask) <pred> rhs`, the header-word tests of the release.
fn masked_cmp(ctx: &mut LowerCtx, word: ValueId, mask: i32, pred: IPred, rhs: i32) -> Operand {
    let and = InstKind::BinOp(SsaBinOp::And, Operand::Value(word), Operand::ConstI32(mask));
    let m = ctx.f.append_inst(ctx.cur_block, and, Type::I32, None);
    let cmp = InstKind::ICmp(pred, Operand::Value(m), Operand::ConstI32(rhs));
    Operand::Value(ctx.f.append_inst(ctx.cur_block, cmp, Type::Bool, None))
}

/// A plain closure's inline dec; answers the block that runs its drop
/// fn when the count reached zero, and the release's end.
fn emit_dec_test(ctx: &mut LowerCtx, val: Operand) -> (BlockId, BlockId) {
    let rc_new = ctx.emit_rc_dec_inline(val);
    let is_zero = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::ICmp(IPred::Eq, rc_new, Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    let drop_blk = ctx.f.add_block();
    let after = ctx.f.add_block();
    cond_br(ctx, Operand::Value(is_zero), drop_blk, after);
    (drop_blk, after)
}

/// The indirect call of a dying closure's own drop fn.
fn emit_drop_fn_call(ctx: &mut LowerCtx, val: Operand, after: BlockId) {
    let drop_fn_ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::Ptr, val, CLOSURE_DROP_FN_OFF),
        Type::Ptr,
        None,
    );
    let drop_void_sig = intern_fn_sig(ctx.fn_sigs, vec![Type::Ptr], Type::Void);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::CallIndirect(
            crate::ssa::IndirectTag::transitional_rt(),
            drop_void_sig,
            Operand::Value(drop_fn_ptr),
            vec![val],
        ),
    );
    ctx.f.set_term(ctx.cur_block, Terminator::Br(after));
}

/// Settle every closure release of the module once the whole program is
/// lowered. Only a value some `any` value entered can be a callable that
/// is no closure cell, and every lane that hands an `any` value to a
/// function slot leaves one of these behind: a call of a kernel in
/// [`ADMITS`] (the check of a function slot, the coercion of a
/// function-typed return), or an `IntToPtr` answering a closure type
/// (the raw box an `F | undefined` slot, a spread-filled parameter or a
/// function value's parameter takes). A program with none of them holds
/// nothing but closure cells in its function slots, so each release
/// tests the static bit alone, and nothing references the generic drop
/// the other leg calls.
pub(crate) fn settle_releases(module: &mut Module) {
    let admits: Vec<FuncId> = (module.funcs.iter().enumerate())
        .filter(|(_, f)| ADMITS.contains(&f.name.as_str()))
        .map(|(i, _)| FuncId(i as u32))
        .collect();
    let admitted = module.funcs.iter().any(|f| {
        (f.blocks.iter().flat_map(|b| &b.insts)).any(|i| match &i.kind {
            InstKind::Call(t, _) => admits.contains(t),
            InstKind::IntToPtr(_) => i
                .result
                .is_some_and(|r| matches!(f.value_type(r), Type::Closure(_))),
            _ => false,
        })
    });
    if admitted {
        return;
    }
    for f in &mut module.funcs {
        for b in 0..f.blocks.len() {
            if let Some(site) = plain_test(&f.blocks[b]) {
                closure_only(f, b, site);
            }
        }
    }
}

/// The closure release's flags block: the `and` with [`PLAIN_MASK`],
/// the compare with the closure tag, and the leg it takes for any
/// other cell.
struct PlainTest {
    and_at: usize,
    cmp_at: usize,
    other: BlockId,
}

fn plain_test(b: &crate::ssa::Block) -> Option<PlainTest> {
    let Terminator::CondBr {
        cond: Operand::Value(c),
        else_blk,
        ..
    } = b.term
    else {
        return None;
    };
    let cmp_at = b.insts.iter().position(|i| i.result == Some(c))?;
    let InstKind::ICmp(IPred::Eq, Operand::Value(m), Operand::ConstI32(CLOSURE_TAG)) =
        b.insts[cmp_at].kind
    else {
        return None;
    };
    let and_at = b.insts.iter().position(|i| i.result == Some(m))?;
    matches!(
        b.insts[and_at].kind,
        InstKind::BinOp(SsaBinOp::And, _, Operand::ConstI32(PLAIN_MASK))
    )
    .then_some(PlainTest {
        and_at,
        cmp_at,
        other: else_blk,
    })
}

/// Rewrite one release to the static-bit test: a static cell takes the
/// other leg, which now goes straight to the skip, and the generic drop
/// behind it is gone.
fn closure_only(f: &mut crate::ssa::Function, b: usize, site: PlainTest) {
    let blk = &mut f.blocks[b];
    if let InstKind::BinOp(_, _, mask) = &mut blk.insts[site.and_at].kind {
        *mask = Operand::ConstI32(STATIC_BIT);
    }
    if let InstKind::ICmp(_, _, tag) = &mut blk.insts[site.cmp_at].kind {
        *tag = Operand::ConstI32(0);
    }
    let other = &mut f.blocks[site.other.0 as usize];
    let Terminator::CondBr {
        then_blk: skip,
        else_blk: generic,
        ..
    } = other.term
    else {
        unreachable!("the other leg tests the static bit");
    };
    other.insts.clear();
    other.term = Terminator::Br(skip);
    let generic = &mut f.blocks[generic.0 as usize];
    let after = match generic.term {
        Terminator::Br(after) => after,
        _ => unreachable!("the generic drop falls through to the release's end"),
    };
    generic.insts.clear();
    generic.term = Terminator::Br(after);
}

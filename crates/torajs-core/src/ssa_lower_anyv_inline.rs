//! Inline fast arms for `any` values: NaN-box tests and header reads
//! emitted as SSA, with the runtime helper kept as the slow arm for
//! every encoding the fast arm does not cover.

use torajs_abi::nanbox::{TAG_BIT_TYPE_OTHER, TAG_TYPE_NUMBER, TOP_16_MASK};

use crate::ssa::{BinOp, BlockId, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// `recv.length` for an `any` receiver. A plain or substring Str cell
/// answers the u32 length at +8 (an inline Substr keeps a u64 there,
/// never past its parent's u32) boxed as an int32, which is what
/// `__torajs_any_length_get` answers for it; every other encoding —
/// ShortStr, Proxy, wrappers, arrays, null / undefined (TypeError) —
/// and a length past i32 (boxed as a double) take the helper call.
pub(crate) fn lower_any_length(ctx: &mut LowerCtx<'_>, recv: Operand) -> Operand {
    let slot = ctx.alloca(Type::Any, None);
    let hdr_blk = ctx.f.add_block();
    let fast_blk = ctx.f.add_block();
    let slow_blk = ctx.f.add_block();
    let done_blk = ctx.f.add_block();

    let bits = emit_bits(ctx, &recv);
    let is_cell = emit_is_cell(ctx, bits);
    branch(ctx, is_cell, hdr_blk, slow_blk);

    // bytes 4..12 of the cell: type_tag u16 | flags u16 | length low 32
    ctx.cur_block = hdr_blk;
    let p = inst(ctx, InstKind::IntToPtr(Operand::Value(bits)), Type::Ptr);
    let word = inst(
        ctx,
        InstKind::Load(Type::I64, Operand::Value(p), 4),
        Type::I64,
    );
    // one test: the tag is Str and the length fits an int32
    let tag_and_len_sign = 0x8000_0000_0000_FFFFu64 as i64;
    let probe = inst(
        ctx,
        bin(BinOp::And, word, Operand::ConstI64(tag_and_len_sign)),
        Type::I64,
    );
    let is_str = inst(
        ctx,
        InstKind::ICmp(
            IPred::Eq,
            Operand::Value(probe),
            Operand::ConstI64(torajs_abi::Tag::Str as i64),
        ),
        Type::Bool,
    );
    branch(ctx, is_str, fast_blk, slow_blk);

    ctx.cur_block = fast_blk;
    let len = inst(
        ctx,
        bin(BinOp::LShr, word, Operand::ConstI64(32)),
        Type::I64,
    );
    let boxed = inst(
        ctx,
        bin(BinOp::Or, len, Operand::ConstI64(TAG_TYPE_NUMBER as i64)),
        Type::I64,
    );
    let v = inst(ctx, InstKind::IntToPtr(Operand::Value(boxed)), Type::Any);
    store_and_join(ctx, Operand::Value(v), slot, done_blk);

    ctx.cur_block = slow_blk;
    let v = inst(
        ctx,
        InstKind::Call(ctx.intrinsics.any_length_get, vec![recv]),
        Type::Any,
    );
    ctx.emit_throw_check(None);
    store_and_join(ctx, Operand::Value(v), slot, done_blk);

    ctx.cur_block = done_blk;
    Operand::Value(inst(
        ctx,
        InstKind::Load(Type::Any, Operand::Value(slot), 0),
        Type::Any,
    ))
}

/// `arr[idx]` of an `Array<Any>` as a BORROWED any value, answering
/// what `__torajs_arr_get_any_boxed` answers. A non-null array with
/// FLAG_ARR_ANY and neither the sparse-tail nor the exotic-index bit,
/// and an index below its length, hand back the slot inline (a
/// slot-hole cell only when the slot is not the hole word); null, out
/// of range (the arguments bag lives there), a typed block behind the
/// view, either bit and a hole take the call. The header tests are the
/// ones [`arr_get_any_elem`] makes: an exotic-index cell gives the same
/// answer either way, and both lanes then share the flags masks.
pub(crate) fn arr_get_any_borrowed(ctx: &mut LowerCtx<'_>, arr: Operand, idx: Operand) -> ValueId {
    let exotic = torajs_abi::FLAG_ARR_EXOTIC_INDEX;
    arr_get_any_inline(
        ctx,
        arr,
        idx,
        exotic,
        HoleArm::Undefined,
        |ctx, arr, idx| {
            inst(
                ctx,
                InstKind::Call(ctx.intrinsics.arr_get_any_boxed, vec![arr, idx]),
                Type::Any,
            )
        },
    )
}

/// `arr[idx]` of an `Array<Any>` under [[Get]] (ES §10.1.8.1), as a
/// borrowed any value: the fast arm of [`arr_get_any_borrowed`], and
/// the slow arm is the tag / value pair,
/// which runs an accessor element's getter (and its throw check) and
/// continues a hole to the prototype — neither of which the borrowed
/// read does.
pub(crate) fn arr_get_any_elem(ctx: &mut LowerCtx<'_>, arr: Operand, idx: Operand) -> ValueId {
    arr_get_any_inline(
        ctx,
        arr,
        idx,
        torajs_abi::FLAG_ARR_EXOTIC_INDEX,
        HoleArm::Prototype,
        crate::ssa_lower_index_any_key::emit_any_elem_pair,
    )
}

/// What a read of a slot hole answers.
#[derive(Clone, Copy)]
enum HoleArm {
    /// `undefined`: the borrowed read does not consult the prototype
    Undefined,
    /// `undefined` while the builtin chain holds no index property,
    /// else the slow arm's walk
    Prototype,
}

fn arr_get_any_inline(
    ctx: &mut LowerCtx<'_>,
    arr: Operand,
    idx: Operand,
    slow_flags: u16,
    hole: HoleArm,
    slow: impl FnOnce(&mut LowerCtx<'_>, Operand, Operand) -> ValueId,
) -> ValueId {
    use crate::ssa_lower::ARR_LEN_OFF;
    use torajs_abi::{FLAG_ARR_ANY, FLAG_ARR_ANY_HOLEY, FLAG_ARR_SPARSE_TAIL};
    let slot = ctx.alloca(Type::Any, None);
    let len_blk = ctx.f.add_block();
    let hdr_blk = ctx.f.add_block();
    let elem_blk = ctx.f.add_block();
    let holey_blk = ctx.f.add_block();
    let hit_blk = ctx.f.add_block();
    let slow_blk = ctx.f.add_block();
    let done_blk = ctx.f.add_block();

    let bits = emit_bits(ctx, &arr);
    let non_null = inst(ctx, cmp_zero(IPred::Ne, bits), Type::Bool);
    branch(ctx, non_null, len_blk, slow_blk);

    ctx.cur_block = len_blk;
    let len = inst(ctx, InstKind::Load(Type::I64, arr, ARR_LEN_OFF), Type::I64);
    let in_range = inst(
        ctx,
        InstKind::ICmp(IPred::Ult, idx, Operand::Value(len)),
        Type::Bool,
    );
    branch(ctx, in_range, hdr_blk, slow_blk);

    // flags are the header word's top 16 bits; only a slot-hole cell
    // holds the word `0` in range, so with that bit clear every slot is
    // a value and the read needs no per-element hole test
    ctx.cur_block = hdr_blk;
    let word = inst(ctx, InstKind::Load(Type::I64, arr, 0), Type::I64);
    let mask = FLAG_ARR_ANY | FLAG_ARR_ANY_HOLEY | FLAG_ARR_SPARSE_TAIL | slow_flags;
    let flags = inst(
        ctx,
        bin(BinOp::And, word, Operand::ConstI64((mask as i64) << 48)),
        Type::I64,
    );
    let dense_any = flags_are(ctx, flags, FLAG_ARR_ANY);
    branch(ctx, dense_any, elem_blk, holey_blk);

    ctx.cur_block = elem_blk;
    let v = load_any_slot(ctx, arr, idx);
    store_and_join(ctx, Operand::Value(v), slot, done_blk);

    // a slot-hole cell stays one once filled: it keeps the inline read
    // and tests the slot for the hole word instead. The test masks the
    // slot-hole bit out of the same masked flags, so a loop keeping them
    // in a register keeps one register for both tests, and the mask is
    // one a test instruction encodes in place.
    ctx.cur_block = holey_blk;
    let not_holey = !crate::ssa::HEADER_WORD_ARR_ANY_HOLEY;
    let rest = inst(
        ctx,
        bin(BinOp::And, flags, Operand::ConstI64(not_holey)),
        Type::I64,
    );
    let holey_any = flags_are(ctx, rest, FLAG_ARR_ANY);
    let holey_read = ctx.f.add_block();
    branch(ctx, holey_any, holey_read, slow_blk);

    ctx.cur_block = holey_read;
    let v = load_any_slot(ctx, arr, idx);
    let v_bits = emit_bits(ctx, &Operand::Value(v));
    let present = inst(ctx, cmp_zero(IPred::Ne, v_bits), Type::Bool);
    let hole_blk = ctx.f.add_block();
    branch(ctx, present, hit_blk, hole_blk);

    ctx.cur_block = hit_blk;
    store_and_join(ctx, Operand::Value(v), slot, done_blk);

    ctx.cur_block = hole_blk;
    if let HoleArm::Prototype = hole {
        emit_hole_chain_probe(ctx, arr, slow_blk);
    }
    let undef = inst(
        ctx,
        InstKind::IntToPtr(Operand::ConstI64(
            torajs_abi::nanbox::VALUE_UNDEFINED as i64,
        )),
        Type::Any,
    );
    store_and_join(ctx, Operand::Value(undef), slot, done_blk);

    ctx.cur_block = slow_blk;
    let v = slow(ctx, arr, idx);
    store_and_join(ctx, Operand::Value(v), slot, done_blk);

    ctx.cur_block = done_blk;
    inst(
        ctx,
        InstKind::Load(Type::Any, Operand::Value(slot), 0),
        Type::Any,
    )
}

/// `(arr) -> i64`: non-zero when a hole of `arr` reads `undefined`
/// without the prototype walk (torajs-arr).
const HOLE_IS_UNDEFINED: &str = "__torajs_arr_hole_is_undefined";

/// Declare the leaf [`emit_hole_chain_probe`] calls.
pub(crate) fn declare(module: &mut crate::ssa::Module, fn_table: &mut crate::ssa::FnTable) {
    crate::ssa_lower::declare_intrinsic(
        module,
        fn_table,
        HOLE_IS_UNDEFINED,
        &[Type::Ptr],
        Type::I64,
    );
}

/// A hole read's prototype test, emitted where the hole arm starts: on
/// to `slow_blk` (the walk) unless the leaf finds the array plain and
/// its builtin chain without an index property, otherwise on in a fresh
/// block that answers `undefined`. The leaf reads the array's flags and
/// three runtime words, writes nothing and runs no user code; it is handed
/// the array rather than the header word the dense test loaded, so a
/// loop that keeps only the masked flags in a register keeps doing so.
fn emit_hole_chain_probe(ctx: &mut LowerCtx<'_>, arr: Operand, slow_blk: BlockId) {
    let undef_blk = ctx.f.add_block();
    let leaf = ctx.fn_table[HOLE_IS_UNDEFINED];
    let r = inst(ctx, InstKind::Call(leaf, vec![arr]), Type::I64);
    let plain = inst(ctx, cmp_zero(IPred::Ne, r), Type::Bool);
    branch(ctx, plain, undef_blk, slow_blk);
    ctx.cur_block = undef_blk;
}

/// `flags == set << 48`: the masked header flags hold exactly `set`.
fn flags_are(ctx: &mut LowerCtx<'_>, flags: ValueId, set: u16) -> ValueId {
    inst(
        ctx,
        InstKind::ICmp(
            IPred::Eq,
            Operand::Value(flags),
            Operand::ConstI64((set as i64) << 48),
        ),
        Type::Bool,
    )
}

/// The slot word at `idx` of an `any[]` whose index is in range.
fn load_any_slot(ctx: &mut LowerCtx<'_>, arr: Operand, idx: Operand) -> ValueId {
    use crate::ssa_lower::ARR_DATA_PTR_OFF;
    let data = inst(
        ctx,
        InstKind::Load(Type::Ptr, arr, ARR_DATA_PTR_OFF),
        Type::Ptr,
    );
    let off = inst(
        ctx,
        InstKind::BinOp(BinOp::Shl, idx, Operand::ConstI64(3)),
        Type::I64,
    );
    inst(
        ctx,
        InstKind::LoadDyn(Type::Any, Operand::Value(data), Operand::Value(off)),
        Type::Any,
    )
}

pub(crate) fn emit_bits(ctx: &mut LowerCtx<'_>, v: &Operand) -> ValueId {
    inst(ctx, InstKind::PtrToInt(*v), Type::I64)
}

/// `bits` is a heap cell: non-zero with the top 16 bits and
/// TAG_BIT_TYPE_OTHER clear (every number, ShortStr and sentinel
/// encoding sets one of them).
pub(crate) fn emit_is_cell(ctx: &mut LowerCtx<'_>, bits: ValueId) -> ValueId {
    let mask = (TOP_16_MASK | TAG_BIT_TYPE_OTHER) as i64;
    let tagged = inst(
        ctx,
        bin(BinOp::And, bits, Operand::ConstI64(mask)),
        Type::I64,
    );
    let untagged = inst(ctx, cmp_zero(IPred::Eq, tagged), Type::Bool);
    let nonzero = inst(ctx, cmp_zero(IPred::Ne, bits), Type::Bool);
    inst(
        ctx,
        InstKind::BinOp(
            BinOp::And,
            Operand::Value(untagged),
            Operand::Value(nonzero),
        ),
        Type::Bool,
    )
}

pub(crate) fn inst(ctx: &mut LowerCtx<'_>, kind: InstKind, ty: Type) -> ValueId {
    ctx.f.append_inst(ctx.cur_block, kind, ty, None)
}

pub(crate) fn bin(op: BinOp, a: ValueId, b: Operand) -> InstKind {
    InstKind::BinOp(op, Operand::Value(a), b)
}

pub(crate) fn cmp_zero(pred: IPred, v: ValueId) -> InstKind {
    InstKind::ICmp(pred, Operand::Value(v), Operand::ConstI64(0))
}

pub(crate) fn branch(ctx: &mut LowerCtx<'_>, cond: ValueId, then_blk: BlockId, else_blk: BlockId) {
    let b = ctx.cur_block;
    ctx.f.set_term(
        b,
        Terminator::CondBr {
            cond: Operand::Value(cond),
            then_blk,
            else_blk,
        },
    );
}

pub(crate) fn store_and_join(ctx: &mut LowerCtx<'_>, v: Operand, slot: ValueId, done: BlockId) {
    ctx.f
        .append_void(ctx.cur_block, InstKind::Store(v, Operand::Value(slot), 0));
    let b = ctx.cur_block;
    ctx.f.set_term(b, Terminator::Br(done));
}

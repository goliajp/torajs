//! Reporting a capture box to the cycle collector from a synthesized
//! trace: a closure env's (`ssa_lower_env_trace`) and a suspended async
//! frame's (the e-graph's suspend split). Releasing a box known to hold
//! a Copy payload inline: from a closure env's drop, and where the
//! e-graph opens a call to the runtime's Copy release in a loop.
//!
//! What a holder keeps is the box's value-word pointer, the one
//! compiled code reads and writes through; the collector wants the box,
//! whose header sits [`VALUE_OFF`] below it (`torajs_abi::capture_box`).

use super::{BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId};

/// How far a capture box's value word sits past its header.
pub const VALUE_OFF: i64 = torajs_abi::capture_box::VALUE_OFF as i64;

/// Branch on the value-word pointer `word` at the end of block `b`: a
/// null word (no box, or an edge the collector cut) reports nothing. On
/// a box, answers the block to report it in, the box's header pointer
/// there, and the block both paths join at; the caller ends the report
/// block with a branch to the join.
pub fn on_box(f: &mut Function, b: BlockId, word: ValueId) -> (BlockId, ValueId, BlockId) {
    let report = f.add_block();
    let join = f.add_block();
    let held = InstKind::ICmp(IPred::Ne, Operand::Value(word), Operand::ConstPtrNull);
    let held = f.append_inst(b, held, Type::Bool, None);
    f.set_term(
        b,
        Terminator::CondBr {
            cond: Operand::Value(held),
            then_blk: report,
            else_blk: join,
        },
    );
    let w = f.append_inst(
        report,
        InstKind::PtrToInt(Operand::Value(word)),
        Type::I64,
        None,
    );
    let base = InstKind::BinOp(BinOp::Sub, Operand::Value(w), Operand::ConstI64(VALUE_OFF));
    let base = f.append_inst(report, base, Type::I64, None);
    let base = f.append_inst(
        report,
        InstKind::IntToPtr(Operand::Value(base)),
        Type::Ptr,
        None,
    );
    (report, base, join)
}

/// Release one reference to the Copy box whose value word is `slot`,
/// inline: a null test, the count's decrement and, on zero,
/// `obj_drop_sized(box, 16)` (`free` names it), which codegen opens as
/// a push onto the thread cache's row. Such a box holds no edge and is
/// never offered to the cycle collector's buffer, so nothing else is
/// owed. With `check`, traps first unless the header says a live,
/// unbuffered Copy capture box. Answers the block both paths join at,
/// which has no terminator yet.
pub fn release_copy_inline(
    f: &mut Function,
    b: BlockId,
    slot: ValueId,
    free: crate::ssa::CallTarget,
    check: bool,
) -> BlockId {
    let (held, hdr, join) = on_box(f, b, slot);
    let held = if check {
        assert_copy_box(f, held, hdr)
    } else {
        held
    };
    let rc = crate::ssa_lower_rc_emit::emit_rc_dec_inline_in_fn(f, held, Operand::Value(hdr));
    let dead = f.append_inst(
        held,
        InstKind::ICmp(IPred::Eq, rc, Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    let free_blk = f.add_block();
    let term = Terminator::CondBr {
        cond: Operand::Value(dead),
        then_blk: free_blk,
        else_blk: join,
    };
    f.set_term(held, term);
    let size = Operand::ConstI64(torajs_abi::capture_box::BOX_SIZE as i64);
    let call = InstKind::Call(free, vec![Operand::Value(hdr), size]);
    f.append_void(free_blk, call);
    f.set_term(free_blk, Terminator::Br(join));
    join
}

/// The trap of [`release_copy_inline`]'s `check` alone, in front of a
/// call to the runtime's Copy release, whose own checks a release
/// build of the runtime does not carry. Answers the block to go on in.
pub fn check_copy_box(f: &mut Function, b: BlockId, slot: ValueId) -> BlockId {
    let (held, hdr, join) = on_box(f, b, slot);
    let held = assert_copy_box(f, held, hdr);
    f.set_term(held, Terminator::Br(join));
    join
}

/// Traps unless `hdr` heads a live Copy capture box that sits in no
/// root buffer.
fn assert_copy_box(f: &mut Function, b: BlockId, hdr: ValueId) -> BlockId {
    use torajs_abi::{FLAG_BUFFERED, FLAG_CAPBOX_COPY, Tag, capture_box::KIND_MASK};
    let hdr = Operand::Value(hdr);
    let mask = 0xFFFF | (((KIND_MASK | FLAG_BUFFERED) as u32) << 16);
    let want = Tag::CaptureBox as u32 | ((FLAG_CAPBOX_COPY as u32) << 16);
    let word = f.append_inst(b, InstKind::Load(Type::I32, hdr, 4), Type::I32, None);
    let bits = InstKind::BinOp(
        BinOp::And,
        Operand::Value(word),
        Operand::ConstI32(mask as i32),
    );
    let bits = f.append_inst(b, bits, Type::I32, None);
    let ok = InstKind::ICmp(
        IPred::Eq,
        Operand::Value(bits),
        Operand::ConstI32(want as i32),
    );
    let ok = f.append_inst(b, ok, Type::Bool, None);
    let b = trap_unless(f, b, ok);
    let rc = f.append_inst(b, InstKind::Load(Type::I32, hdr, 0), Type::I32, None);
    let live = InstKind::ICmp(IPred::Ne, Operand::Value(rc), Operand::ConstI32(0));
    let live = f.append_inst(b, live, Type::Bool, None);
    trap_unless(f, b, live)
}

fn trap_unless(f: &mut Function, b: BlockId, ok: ValueId) -> BlockId {
    let trap = f.add_block();
    let cont = f.add_block();
    let term = Terminator::CondBr {
        cond: Operand::Value(ok),
        then_blk: cont,
        else_blk: trap,
    };
    f.set_term(b, term);
    f.set_term(trap, Terminator::Unreachable);
    cont
}

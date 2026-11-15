//! Releasing a frame's or an env's reference to a capture box.
//!
//! A box whose boxing site knew the payload is a Copy scalar holds no
//! edge and is never offered to the cycle collector's buffer, so its
//! release is the count's decrement and, on zero, the sized free of
//! its block, both inline. Every other box goes to the runtime's
//! `__torajs_capture_box_drop`, which reads the payload kind from the
//! header. The choice is made once per box, where it is made
//! (`LocalInfo::copy_box`, the env's capture metadata), so all the drop
//! points of one box agree and a program whose boxes all hold Copy
//! payloads never links the payload release.

use crate::ssa::capture_box::on_box;
use crate::ssa::{BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId};
use crate::ssa_lower::{Intrinsics, LowerCtx};
use crate::ssa_lower_rc_emit::emit_rc_dec_inline_in_fn;

impl LowerCtx<'_> {
    /// Release this frame's reference to the box whose value word is
    /// at `slot`; lowering goes on in the block this answers.
    pub(crate) fn emit_box_release(&mut self, slot: ValueId, copy_box: bool) {
        self.cur_block =
            emit_box_release_in_fn(self.f, self.cur_block, slot, copy_box, &self.intrinsics);
    }
}

/// [`LowerCtx::emit_box_release`] for a function built outside a
/// `LowerCtx`; answers the block the release ends in. `slot` may be
/// null: the track slot of a loop whose body never ran, an env edge
/// the collector cut.
pub(crate) fn emit_box_release_in_fn(
    f: &mut Function,
    b: BlockId,
    slot: ValueId,
    copy_box: bool,
    intr: &Intrinsics,
) -> BlockId {
    if !copy_box {
        let drop = InstKind::Call(intr.capture_box_drop, vec![Operand::Value(slot)]);
        f.append_void(b, drop);
        return b;
    }
    let (held, hdr, join) = on_box(f, b, slot);
    let held = if cfg!(debug_assertions) || crate::ssa_lower_pass_2_5::value_class_check::strict() {
        assert_copy_box(f, held, hdr)
    } else {
        held
    };
    let rc = emit_rc_dec_inline_in_fn(f, held, Operand::Value(hdr));
    let dead = f.append_inst(
        held,
        InstKind::ICmp(IPred::Eq, rc, Operand::ConstI32(0)),
        Type::Bool,
        None,
    );
    let free = f.add_block();
    let term = Terminator::CondBr {
        cond: Operand::Value(dead),
        then_blk: free,
        else_blk: join,
    };
    f.set_term(held, term);
    let size = Operand::ConstI64(torajs_abi::capture_box::BOX_SIZE as i64);
    let free_call = InstKind::Call(intr.obj_drop_sized, vec![Operand::Value(hdr), size]);
    f.append_void(free, free_call);
    f.set_term(free, Terminator::Br(join));
    join
}

/// A closure literal lowered twice (a loop's slow copy, a copied
/// finally body) has one capture list and one env drop: a capture's
/// box is released inline only where every lowering knew it Copy.
pub(crate) fn agree_copy_boxes(
    caps: &mut [(String, Type, bool, bool)],
    prev: Option<&Vec<(String, Type, bool, bool)>>,
) {
    for (c, p) in caps.iter_mut().zip(prev.into_iter().flatten()) {
        c.3 &= p.0 == c.0 && p.3;
    }
}

/// Traps unless `hdr` heads a live Copy capture box that sits in no
/// root buffer: the inline release skips the kind test, the payload
/// release and the parking the runtime's release does. Emitted only by
/// a debug compiler or under the value-class strict switch.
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

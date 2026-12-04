//! Releasing a frame's or an env's reference to a capture box.
//!
//! A box whose boxing site knew the payload is a Copy scalar holds no
//! edge and is never offered to the cycle collector's buffer, so its
//! release is the count's decrement and, on zero, the sized free of its
//! block. Lowering emits that as a call to the runtime's
//! `__torajs_capture_box_release_copy`, which does only this; the
//! e-graph opens the calls that sit in a loop into the inline sequence
//! once the control flow has its final shape (`copy_box_release`). A
//! closure env's drop, reached through the closure header's function
//! pointer and run once per closure, releases inline from the start.
//! Every other box goes to the runtime's `__torajs_capture_box_drop`,
//! which reads the payload kind from the header. The choice is made
//! once per box, where it is made (`LocalInfo::copy_box`, the env's
//! capture metadata), so all the drop points of one box agree and a
//! program whose boxes all hold Copy payloads never links the payload
//! release.

use std::sync::OnceLock;

use crate::ssa::capture_box::{check_copy_box, release_copy_inline};
use crate::ssa::{BlockId, Function, InstKind, Operand, Type, ValueId};
use crate::ssa_lower::{Intrinsics, LowerCtx};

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
/// null: the track slot of a loop whose body never ran.
fn emit_box_release_in_fn(
    f: &mut Function,
    b: BlockId,
    slot: ValueId,
    copy_box: bool,
    intr: &Intrinsics,
) -> BlockId {
    let entry = if copy_box {
        intr.capture_box_release_copy
    } else {
        intr.capture_box_drop
    };
    // a release build of the runtime carries no checks of its own
    let b = if copy_box && checked() {
        check_copy_box(f, b, slot)
    } else {
        b
    };
    f.append_void(b, InstKind::call(entry, vec![Operand::Value(slot)]));
    b
}

/// A closure env's release of a capture box; `slot` is null for an
/// edge the collector cut.
pub(crate) fn emit_env_box_release(
    f: &mut Function,
    b: BlockId,
    slot: ValueId,
    copy_box: bool,
    intr: &Intrinsics,
) -> BlockId {
    if !copy_box || env_inline_off() {
        return emit_box_release_in_fn(f, b, slot, copy_box, intr);
    }
    release_copy_inline(f, b, slot, intr.obj_drop_sized.into(), checked())
}

/// A debug compiler, or the value-class strict switch, traps before a
/// Copy box's decrement unless the header says a live, unbuffered Copy
/// capture box.
fn checked() -> bool {
    cfg!(debug_assertions) || crate::ssa_lower_pass_2_5::value_class_check::strict()
}

/// `TORAJS_ENV_BOX_INLINE_OFF=1`: an env's drop calls the runtime's
/// Copy release instead (bisect gate). Read once per process.
fn env_inline_off() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::var("TORAJS_ENV_BOX_INLINE_OFF").as_deref() == Ok("1"))
}

/// A closure literal lowered twice (a loop's slow copy, a copied
/// finally body) has one capture list and one env drop: a capture's
/// box takes the Copy release only where every lowering knew it Copy.
pub(crate) fn agree_copy_boxes(
    caps: &mut [(String, Type, bool, bool)],
    prev: Option<&Vec<(String, Type, bool, bool)>>,
) {
    for (c, p) in caps.iter_mut().zip(prev.into_iter().flatten()) {
        c.3 &= p.0 == c.0 && p.3;
    }
}

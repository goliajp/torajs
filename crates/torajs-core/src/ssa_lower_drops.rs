//! Fn-exit drop emission — owned-local and module-global cleanup
//! sequences appended at every fall-through / return exit (extracted
//! from `ssa_lower.rs`, file-size known-debt #1).
//!
//! Both emitters walk HashMap-backed tables, so both sort before
//! emitting: HashMap iteration order is random per process, and an
//! unsorted walk leaks that randomness into the emitted drop-call
//! sequence, making `tr build` output non-reproducible (the bench
//! artifact-hash gate then flags spurious diffs on every tr rebuild).

mod box_release;

pub(crate) use box_release::{agree_copy_boxes, emit_env_box_release};

use crate::ssa::GlobalTarget;
use crate::ssa::{InstKind, Operand, Type, ValueId};
use crate::ssa_lower::{LocalInfo, LowerCtx};

impl LowerCtx<'_> {
    /// RFC 20260710 — was this (shadow-restored) binding promoted to
    /// a non-Copy capture box by its let-decl site? Re-derives the
    /// promotion predicate — the scope-close set cleanup removes the
    /// inner name, and the restore re-inserts iff the OUTER binding
    /// was itself boxed (owner-marked: moved, not borrowed).
    pub(crate) fn binding_is_boxed_noncopy(&self, _name: &str, info: &LocalInfo) -> bool {
        // The binding's own record, not the name-keyed sets: a
        // forward-opened box (`open_box`), a for-of or param box is
        // boxed without the name being in `mutated_captured_lets`, and
        // the sets cannot tell a shadowing plain binding from the boxed
        // one it shadows (rotation 639).
        info.boxed && !info.ty.is_copy() && info.ty != Type::Substr
    }

    /// The capture-box allocator for a payload of static type `ty`,
    /// which records the payload kind in the box's flags.
    pub(crate) fn capture_box_alloc_fid(&self, ty: Type) -> crate::ssa::Kernel {
        let kind = crate::ssa_lower_intrinsics_obj_capture::BoxKind::of(ty);
        self.intrinsics.capture_box_alloc[kind as usize]
    }

    /// The capture boxes this frame holds a reference to, each with its
    /// `LocalInfo::copy_box`, in the order its exit releases them: the
    /// Copy payloads, then the rest, each group latest-declared first.
    /// One answer for the exit drops below and for what a suspended
    /// async frame reports (`held`), so the boxes a collected frame
    /// releases are the ones a cancelled one would.
    ///
    /// An escape-promoted Copy local holds the frame's stake (alloc =
    /// rc 1, each capturing env +1), and so does a promoted non-Copy
    /// one. `!info.borrowed`: a closure-body preamble byref binding
    /// borrows its box, the env owns that stake. A body that mints a
    /// nested closure over the same name lands it in this fn's
    /// `escape_captured_lets` too, and releasing it here would free
    /// the box under the outer frame and the env.
    pub(crate) fn owned_boxes(&self) -> Vec<(ValueId, bool)> {
        let mut copy: Vec<(ValueId, bool)> = Vec::new();
        let mut heap: Vec<(ValueId, bool)> = Vec::new();
        for (name, info) in &self.locals {
            if info.borrowed {
                continue;
            }
            if info.ty.is_copy() && info.boxed && self.escape_captured_lets.contains(name) {
                copy.push((info.slot, info.copy_box));
            } else if self.boxed_noncopy_lets.contains(name) {
                heap.push((info.slot, info.copy_box));
            }
        }
        copy.sort_by_key(|b| std::cmp::Reverse(b.0.0));
        heap.sort_by_key(|b| std::cmp::Reverse(b.0.0));
        copy.extend(heap);
        copy
    }

    pub(crate) fn emit_drops_for_owned_locals(&mut self) {
        // Snapshot to avoid borrowing self.locals while we emit instructions
        // (which need &mut self.f). Cheap: bench cases have <10 locals each.
        // 11-A2-a — skip stack-alloced locals: their backing storage is
        // reclaimed by fn return; no rc-dec / obj_drop_sized needed.
        // r503 — a class prologue cell (`__class_<C>` / `__proto_<C>`,
        // `: any`, a local of the fn that declared the class) releases
        // through a link seam the judgment NOPs together with the
        // register call: a cell the registry never held and no
        // reader can reach is unobservable after exit, and the
        // generic any-drop it would otherwise call roots the cycle /
        // weak worlds from the user main.
        let mut to_drop: Vec<(ValueId, Type, bool)> = self
            .locals
            .iter()
            .filter(|(name, info)| {
                !info.moved && !info.ty.is_copy() && !self.stack_alloced_locals.contains(*name)
            })
            .map(|(name, info)| {
                let class_cell = info.ty == Type::Any
                    && crate::ssa_lower_closure::class_sentinel_name(self, name);
                (info.slot, info.ty, class_cell)
            })
            .collect();
        // Drop in declaration reverse (slot ids are allocated in
        // declaration order), the textbook LIFO destruction order.
        to_drop.sort_by_key(|&(slot, _, _)| std::cmp::Reverse(slot.0));
        for (slot, ty, class_cell) in to_drop {
            let val = self.f.append_inst(
                self.cur_block,
                InstKind::Load(ty, Operand::Value(slot), 0),
                ty,
                None,
            );
            if class_cell {
                self.f.append_void(
                    self.cur_block,
                    InstKind::call(
                        self.intrinsics.class_cell_release,
                        vec![Operand::Value(val)],
                    ),
                );
            } else {
                self.emit_drop_value(Operand::Value(val), ty);
            }
        }
        for (slot, copy_box) in self.owned_boxes() {
            self.emit_box_release(slot, copy_box);
        }
    }

    /// K.4 — drop refcount-typed module data globals at the
    /// fall-through `main` exit so the heap doesn't leak. Iterated in
    /// sorted name order for deterministic codegen across runs.
    /// Throw-out-of-main exits skip this (process abort cleans up the
    /// heap; emitting drops on an unwind path would need finally-style
    /// glue that's out of scope for K.4). Only fires inside the
    /// synthesized `main` fn.
    pub(crate) fn emit_drops_for_globals(&mut self) {
        if !self.is_main_fn {
            return;
        }
        let mut entries: Vec<(String, Type)> = self
            .globals
            .iter()
            .filter(|(_, ty)| ty.is_refcounted())
            .map(|(n, t)| (n.clone(), *t))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, ty) in entries {
            let class_cell =
                ty == Type::Any && crate::ssa_lower_closure::class_sentinel_name(self, &name);
            let ptr = self.f.append_inst(
                self.cur_block,
                InstKind::GlobalRef(GlobalTarget::Data(self.globals.id(&name))),
                Type::Ptr,
                None,
            );
            let v = self.f.append_inst(
                self.cur_block,
                InstKind::Load(ty, Operand::Value(ptr), 0),
                ty,
                None,
            );
            // r503 — a closure-captured class cell lives here as a
            // global; same seam as the local case above.
            if class_cell {
                self.f.append_void(
                    self.cur_block,
                    InstKind::call(self.intrinsics.class_cell_release, vec![Operand::Value(v)]),
                );
            } else {
                self.emit_drop_value(Operand::Value(v), ty);
            }
        }
    }
}

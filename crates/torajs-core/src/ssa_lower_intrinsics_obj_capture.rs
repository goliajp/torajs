//! Pass 0 `declare_intrinsic` group: obj alloc/drop + cycle unbuffer +
//! capture-box rc.
//!
//! chunk 111 scale-up of the multi-sub-sibling Pass 0 split that began
//! in `ssa_lower_intrinsics_print_str` (chunk 110). 7 declarations:
//!
//! - `__torajs_obj_alloc(size)` / `__torajs_obj_drop_sized(p, size)` —
//!   P2.4.c heap alloc + Phase 2e item 14 sized drop ABI. Callsite
//!   knows the alloc byte size (env block `CLOSURE_CAP_BASE_OFF +
//!   N_caps*8`, typed Obj `OBJ_HEADER_SIZE + N_fields*8`) so passing
//!   it inline lets the runtime bucket the TLAB.push without a
//!   SpanRegistry lookup or SHIM_HEADER read.
//! - `__torajs_value_drop_heap(p)` — V3-05 runtime tag-dispatched
//!   drop, routed by `emit_drop_value`'s recursion guard when a
//!   self-referential class field would inline the same Obj drop a
//!   second time. V3-09 wires class_layouts metadata for proper child
//!   drops.
//! - `__torajs_cycle_unbuffer(p)` — V3-10.b scrub of the cycle buffer
//!   before `p`'s memory is freed. Inline drop emits the call only
//!   when sid is a declared class (anonymous structs never enter the
//!   buffer).
//! - `__torajs_capture_box_alloc(size) -> ptr` / `_inc(p)` / `_drop(p)`
//!   — T-15.g.5 refcounted capture box for escape-captured Copy lets
//!   (number / boolean). Replaces the previous `obj_alloc(8) + Store
//!   init_val` pair so the box can be safely shared across multiple
//!   capturing closures. Layout: 8-byte rc header + 8-byte value; the
//!   returned pointer points at the VALUE slot so all existing
//!   Load/Store sites in the body still use offset 0.

use crate::ssa::{FuncId, Module, Type};
use crate::ssa_lower::declare_intrinsic;

/// torajs-cycle's free of an object cell by what the cell itself
/// says: its class tag's layout row, or its own tag's drop. Reached
/// by name: `ssa_lower_pass_2_5::cell_size` routes a typed object
/// drop through it where the static layout cannot size the cell.
pub(crate) const OBJ_FREE_CELL_SYM: &str = "__torajs_obj_free_cell";
pub(crate) const OBJ_DROP_SIZED_SYM: &str = "__torajs_obj_drop_sized";
/// The stand-in for the tag test in front of an inline object drop
/// (`ssa_lower_emit_drop_value::tag_gate`). Never defined: every call
/// is settled before lowering hands the module on.
pub(crate) const TAG_GATE_MARK_SYM: &str = "__torajs_tag_gate_mark";

pub(crate) struct ObjCaptureIds {
    pub obj_alloc: FuncId,
    pub obj_drop_sized: FuncId,
    pub value_drop_heap: FuncId,
    pub obj_drop_rc: FuncId,
    pub cycle_unbuffer: FuncId,
    pub closure_drop_props_slow: FuncId,
    pub obj_props_drop_slow: FuncId,
    pub obj_buffer_slow: FuncId,
    pub capture_box_alloc: FuncId,
    pub capture_box_inc: FuncId,
    pub capture_box_drop: FuncId,
    pub capture_box_drop_heap: FuncId,
    pub capture_box_drop_any: FuncId,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> ObjCaptureIds {
    declare_intrinsic(
        module,
        fn_table,
        OBJ_FREE_CELL_SYM,
        &[Type::Ptr],
        Type::Void,
    );
    declare_intrinsic(
        module,
        fn_table,
        TAG_GATE_MARK_SYM,
        &[Type::Ptr],
        Type::Bool,
    );
    ObjCaptureIds {
        obj_alloc: declare_intrinsic(
            module,
            fn_table,
            "__torajs_obj_alloc",
            &[Type::I64],
            Type::Ptr,
        ),
        obj_drop_sized: declare_intrinsic(
            module,
            fn_table,
            OBJ_DROP_SIZED_SYM,
            &[Type::Ptr, Type::I64],
            Type::Void,
        ),
        value_drop_heap: declare_intrinsic(
            module,
            fn_table,
            "__torajs_value_drop_heap",
            &[Type::Ptr],
            Type::Void,
        ),
        // the runtime's layout-table release of a class instance: the
        // synthesized `__drop_<C>` hands over a cell whose tag is not
        // its sid's (a derived instance in a base-typed slot)
        obj_drop_rc: declare_intrinsic(
            module,
            fn_table,
            "__torajs_obj_drop_rc",
            &[Type::Ptr],
            Type::Void,
        ),
        cycle_unbuffer: declare_intrinsic(
            module,
            fn_table,
            "__torajs_cycle_unbuffer",
            &[Type::Ptr],
            Type::Void,
        ),
        // A5 (RFC 20260824-s2-5 刀 4) — the closure env-drop's two
        // speculative legs behind link seams (defaults in
        // torajs-dispatch): the props-bag release and the cycle
        // buffer scrub of a FLAG_BUFFERED cell.
        closure_drop_props_slow: declare_intrinsic(
            module,
            fn_table,
            "__torajs_closure_drop_props_slow",
            &[Type::Ptr],
            Type::Void,
        ),
        obj_props_drop_slow: declare_intrinsic(
            module,
            fn_table,
            "__torajs_obj_props_drop_slow",
            &[Type::Ptr],
            Type::Void,
        ),
        obj_buffer_slow: declare_intrinsic(
            module,
            fn_table,
            "__torajs_obj_buffer_slow",
            &[Type::Ptr],
            Type::Void,
        ),
        capture_box_alloc: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_alloc",
            &[Type::I64],
            Type::Ptr,
        ),
        capture_box_inc: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_inc",
            &[Type::Ptr],
            Type::Void,
        ),
        capture_box_drop: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_drop",
            &[Type::Ptr],
            Type::Void,
        ),
        capture_box_drop_heap: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_drop_heap",
            &[Type::Ptr],
            Type::Void,
        ),
        capture_box_drop_any: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_drop_any",
            &[Type::Ptr],
            Type::Void,
        ),
    }
}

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
//! - `__torajs_capture_box_alloc{,_any,_copy}(init) -> ptr` / `_inc(p)`
//!   / `_drop(p)` / `_retype(p, kind)` — the refcounted
//!   capture box a captured and written binding lives in, shared by
//!   every capturing closure. Layout: the universal heap header, then
//!   the value word; the returned pointer points at the value word so
//!   every Load/Store site in the body uses offset 0. The alloc entry
//!   names the payload kind the box's flags record.

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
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
/// The capture-box allocators, indexed by [`BoxKind`]: the payload is
/// a heap pointer, a NaN-boxed `any`, or a Copy scalar.
pub(crate) const CAPTURE_BOX_ALLOC_SYMS: [&str; 3] = [
    "__torajs_capture_box_alloc",
    "__torajs_capture_box_alloc_any",
    "__torajs_capture_box_alloc_copy",
];

/// What a capture box's value word holds, as its allocation records it
/// (`torajs_abi::capture_box`). Indexes `capture_box_alloc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoxKind {
    Heap = 0,
    Any = 1,
    Copy = 2,
}

impl BoxKind {
    /// The kind a payload of static type `ty` takes.
    pub(crate) fn of(ty: Type) -> Self {
        if ty.is_copy() {
            BoxKind::Copy
        } else if ty == Type::Any {
            BoxKind::Any
        } else {
            BoxKind::Heap
        }
    }

    /// The header flag bits this kind is recorded as.
    pub(crate) fn flags(self) -> u16 {
        match self {
            BoxKind::Heap => 0,
            BoxKind::Any => torajs_abi::FLAG_CAPBOX_ANY,
            BoxKind::Copy => torajs_abi::FLAG_CAPBOX_COPY,
        }
    }
}

pub(crate) struct ObjCaptureIds {
    pub obj_alloc: Kernel,
    pub obj_drop_sized: Kernel,
    pub value_drop_heap: Kernel,
    pub obj_drop_rc: Kernel,
    pub cycle_unbuffer: Kernel,
    pub closure_drop_props_slow: Kernel,
    pub obj_props_drop_slow: Kernel,
    pub obj_buffer_slow: Kernel,
    pub capture_box_alloc: [Kernel; 3],
    pub capture_box_retype: Kernel,
    pub capture_box_inc: Kernel,
    pub capture_box_drop: Kernel,
    pub capture_box_release_copy: Kernel,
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
        capture_box_alloc: CAPTURE_BOX_ALLOC_SYMS
            .map(|name| declare_intrinsic(module, fn_table, name, &[Type::I64], Type::Ptr)),
        capture_box_retype: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_retype",
            &[Type::Ptr, Type::I64],
            Type::Void,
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
        capture_box_release_copy: declare_intrinsic(
            module,
            fn_table,
            "__torajs_capture_box_release_copy",
            &[Type::Ptr],
            Type::Void,
        ),
    }
}

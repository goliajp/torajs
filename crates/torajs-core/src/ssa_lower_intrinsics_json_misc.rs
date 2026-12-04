//! Pass 0 `declare_intrinsic` group: JSON.stringify runtime +
//! stderr print + Array immutable ops (flat / concat
//! / reverse / fill / copy_within).
//!
//! chunk 133 continuation of the Pass 0 multi-sub-sibling split
//! (chunks 110-132). 23 declarations covering the contiguous source
//! block from `json_quote_str` through `arr_copy_within`, just
//! before the throw state runtime.
//!
//! Subgroups (source order):
//! - **`json_quote_str(s) -> Str`** — quote helper.
//! - **JSON builder** (V0.2 P14-S5 fast path for `lower_json_stringify`
//!   Type::Obj arm — replaces a 16-call `str_concat` chain with the
//!   accumulator API; O(N²) → O(N)). `jsb_new(cap)` / `_push_byte` /
//!   `_push_str_raw` / `_push_str_quoted` / `_push_i64` / `_push_bool`
//!   / `_finalize -> Str`. See `crates/torajs-str/src/json_builder.rs`.
//! - **Array immutable / bulk ops**:
//!   - `arr_flat(arr) -> Ptr` (depth-1 flatten of typed Array<Array<T>>).
//!   - `arr_flat_any(arr) -> Ptr` (Array<Any> flatten).
//!   - `arr_extend_typed_into_any(dst, src, src_tag) -> Ptr` — bulk
//!     extend a typed src into an Array<Any> dst, wrapping each src
//!     element as the given AnyValue tag.
//!   - `arr_concat(a, b) -> Ptr`.
//!   - `arr_reverse(arr) -> Ptr` (in-place; returns receiver).
//!   - `arr_fill(arr, val, start, end) -> Ptr`.
//!   - `arr_copy_within(arr, target, start, end) -> Ptr`.

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct JsonMiscIds {
    pub json_quote_str: Kernel,
    pub json_quote_str_top: Kernel,
    pub jsb_new: Kernel,
    pub jsb_push_byte: Kernel,
    pub jsb_push_str_raw: Kernel,
    pub jsb_push_str_quoted: Kernel,
    pub jsb_push_i64: Kernel,
    pub jsb_push_bool: Kernel,
    pub jsb_finalize: Kernel,
    pub jsb_begin_field: Kernel,
    pub jsb_push_field_str: Kernel,
    pub jsb_stringify_shape: Kernel,
    pub json_obj_sep: Kernel,
    pub json_indent: Kernel,
    pub json_colon: Kernel,
    pub json_close_indent: Kernel,
    pub arr_flat: Kernel,
    pub arr_flat_any: Kernel,
    pub arr_extend_typed_into_any: Kernel,
    pub arr_concat: Kernel,
    pub arr_reverse: Kernel,
    pub arr_fill: Kernel,
    pub arr_copy_within: Kernel,
}

// CARVE-OUT: dispatch table — back-to-back `declare_intrinsic` calls
// filling one `JsonMiscIds` struct literal, three shared param slices
// and nothing else. Same shape and same reason as the sibling
// intrinsics declare tables (`map_set`, `print_freeze`, `promise`,
// `any_substrate`): the field order is what callers read the ids back
// out by, so the body is data, not branches. Grows one entry per new
// intrinsic.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> JsonMiscIds {
    let ptr1 = &[Type::Ptr][..];
    JsonMiscIds {
        json_quote_str: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_quote_str",
            &[Type::Str],
            Type::Str,
        ),
        json_quote_str_top: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_quote_str_top",
            &[Type::Str],
            Type::Str,
        ),
        jsb_new: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_new",
            &[Type::I64],
            Type::Ptr,
        ),
        jsb_push_byte: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_push_byte",
            &[Type::Ptr, Type::I64],
            Type::Void,
        ),
        jsb_push_str_raw: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_push_str_raw",
            &[Type::Ptr, Type::Str],
            Type::Void,
        ),
        jsb_push_str_quoted: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_push_str_quoted",
            &[Type::Ptr, Type::Str],
            Type::Void,
        ),
        jsb_push_i64: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_push_i64",
            &[Type::Ptr, Type::I64],
            Type::Void,
        ),
        jsb_push_bool: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_push_bool",
            &[Type::Ptr, Type::Bool],
            Type::Void,
        ),
        jsb_finalize: declare_intrinsic(module, fn_table, "__torajs_jsb_finalize", ptr1, Type::Str),
        // Chunk 658 — runtime comma protocol + Str-field key skip
        // (§25.5.2.4 step 8.b: undefined fields don't emit a key).
        jsb_begin_field: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_begin_field",
            ptr1,
            Type::Void,
        ),
        jsb_push_field_str: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_push_field_str",
            &[Type::Ptr, Type::Str, Type::Str],
            Type::Void,
        ),
        jsb_stringify_shape: declare_intrinsic(
            module,
            fn_table,
            "__torajs_jsb_stringify_shape",
            &[Type::Str, Type::Ptr],
            Type::Str,
        ),
        json_obj_sep: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_obj_sep",
            &[Type::Str],
            Type::Str,
        ),
        json_indent: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_indent",
            &[Type::Str, Type::I64],
            Type::Str,
        ),
        json_colon: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_colon",
            &[Type::Str],
            Type::Str,
        ),
        json_close_indent: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_close_indent",
            &[Type::Str, Type::Str, Type::I64],
            Type::Str,
        ),
        arr_flat: declare_intrinsic(module, fn_table, "__torajs_arr_flat", ptr1, Type::Ptr),
        arr_flat_any: declare_intrinsic(module, fn_table, "__torajs_arr_flat_any", ptr1, Type::Ptr),
        arr_extend_typed_into_any: declare_intrinsic(
            module,
            fn_table,
            "__torajs_arr_extend_typed_into_any",
            &[Type::Ptr, Type::Ptr, Type::I64],
            Type::Ptr,
        ),
        arr_concat: declare_intrinsic(
            module,
            fn_table,
            "__torajs_arr_concat",
            &[Type::Ptr, Type::Ptr],
            Type::Ptr,
        ),
        arr_reverse: declare_intrinsic(module, fn_table, "__torajs_arr_reverse", ptr1, Type::Ptr),
        arr_fill: declare_intrinsic(
            module,
            fn_table,
            "__torajs_arr_fill",
            &[Type::Ptr, Type::I64, Type::I64, Type::I64],
            Type::Ptr,
        ),
        arr_copy_within: declare_intrinsic(
            module,
            fn_table,
            "__torajs_arr_copy_within",
            &[Type::Ptr, Type::I64, Type::I64, Type::I64],
            Type::Ptr,
        ),
    }
}

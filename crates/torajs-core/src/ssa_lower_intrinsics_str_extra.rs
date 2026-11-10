//! Pass 0 `declare_intrinsic` group: symbol_to_str +
//! `symbol_description` + Bool/Null/Undefined → String coerce.
//! The `str_*_from` search kernels, declared right after
//! `symbol_to_str`, live with their `_v` twins in
//! [`crate::ssa_lower_str_str_intrinsic::view_args::intrinsics`].
//!
//! chunk 131 continuation of the Pass 0 multi-sub-sibling split
//! (chunks 110-130), covering the short contiguous source block
//! between `_arr_str_etc` and the math block.
//!
//! Subgroups (source order):
//! - `symbol_to_str(Symbol) -> Str` — `Symbol.prototype.toString()`.
//! - `symbol_description(Symbol) -> Str` — `Symbol.prototype.description`.
//! - **Bool/Null/Undefined → String coerce** (V3-18 m1.d + S142):
//!   `bool_to_str(Bool) -> Str` (ToString(true)="true", false="false"),
//!   `null_to_str() -> Str` (always "null"),
//!   `undefined_to_str() -> Str` (always "undefined" — ES §13.15.3
//!   String + Undefined ToPrimitive(Default) → ToString).

use crate::ssa::id_hash::HashMap;

use crate::ssa::{FuncId, Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct StrExtraIds {
    pub symbol_to_str: FuncId,
    pub str_arg: crate::ssa_lower_str_str_intrinsic::view_args::intrinsics::StrArgIds,
    pub symbol_description: FuncId,
    pub bool_to_str: FuncId,
    pub null_to_str: FuncId,
    pub undefined_to_str: FuncId,
    pub str_uri_encode: FuncId,
    pub str_uri_decode: FuncId,
    pub str_escape: FuncId,
    pub str_unescape: FuncId,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) -> StrExtraIds {
    StrExtraIds {
        symbol_to_str: declare_intrinsic(
            module,
            fn_table,
            "__torajs_symbol_to_str",
            &[Type::Symbol],
            Type::Str,
        ),
        str_arg: crate::ssa_lower_str_str_intrinsic::view_args::intrinsics::declare(
            module, fn_table,
        ),
        symbol_description: declare_intrinsic(
            module,
            fn_table,
            "__torajs_symbol_description",
            &[Type::Symbol],
            Type::Str,
        ),
        bool_to_str: declare_intrinsic(
            module,
            fn_table,
            "__torajs_bool_to_str",
            &[Type::Bool],
            Type::Str,
        ),
        null_to_str: declare_intrinsic(module, fn_table, "__torajs_null_to_str", &[], Type::Str),
        undefined_to_str: declare_intrinsic(
            module,
            fn_table,
            "__torajs_undefined_to_str",
            &[],
            Type::Str,
        ),
        // §19.2.6 URI kernels (torajs-str uri.rs) — (Str, component
        // flag) → fresh Str; the malformed path records a pending
        // URIError, so call sites emit a throw check.
        str_uri_encode: declare_intrinsic(
            module,
            fn_table,
            "__torajs_str_uri_encode",
            &[Type::Str, Type::I64],
            Type::Str,
        ),
        str_uri_decode: declare_intrinsic(
            module,
            fn_table,
            "__torajs_str_uri_decode",
            &[Type::Str, Type::I64],
            Type::Str,
        ),
        // §B.2.1 escape / unescape (torajs-str escape.rs) — Str →
        // fresh Str, and neither can fail: Annex B keeps whatever it
        // cannot parse, so no throw check follows these.
        str_escape: declare_intrinsic(
            module,
            fn_table,
            "__torajs_str_escape",
            &[Type::Str],
            Type::Str,
        ),
        str_unescape: declare_intrinsic(
            module,
            fn_table,
            "__torajs_str_unescape",
            &[Type::Str],
            Type::Str,
        ),
    }
}

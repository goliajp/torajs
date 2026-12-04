//! Pass 0 `declare_intrinsic` group: ES2026 json-parse-with-source
//! kernels (torajs-anyvalue `json_raw.rs`).
//!
//! `__torajs_json_raw_json(text_any) -> Any` mints the frozen
//! `[[IsRawJSON]]` carrier (§25.5.1; TypeError / SyntaxError via
//! pending-throw). `__torajs_json_is_raw_json(v_any) -> Any` answers
//! the boxed bool slot probe (§25.5.3; never throws). New group per
//! the rotation-255 rule — the `any_substrate` declare fn is a
//! no-growth debt item.

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct JsonRawIds {
    pub json_raw_json: Kernel,
    pub json_is_raw_json: Kernel,
    pub json_parse_any: Kernel,
    pub json_parse_reviver: Kernel,
    /// §25.5.2 with a `replacer` — value + replacer + gap + starting
    /// depth. The static unfold cannot serve it (a replacer may
    /// substitute any node's value at run time), so the whole walk
    /// happens in the kernel.
    pub json_stringify_full: Kernel,
    /// §25.5.2.3 with step 2 already done. The struct lane calls the
    /// `toJSON` hook in the compiler — it has the static signature and
    /// the property key the runtime's own step 2 does not pass — so
    /// its answer is serialized as a VALUE. The ordinary entry would
    /// run step 2 a second time, on the result.
    pub json_stringify_value: Kernel,
    /// The walk over a value under a property of a statically unfolded
    /// composite — value + gap + depth + the key its `toJSON` hook is
    /// called with (§25.5.2.3 step 2).
    pub json_stringify_keyed: Kernel,
    /// RFC 20260801-ns-object-value (JSON extension) — the `JSON`
    /// namespace singleton in a value position.
    pub ns_object_json: Kernel,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> JsonRawIds {
    JsonRawIds {
        json_raw_json: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_raw_json",
            &[Type::Any],
            Type::Any,
        ),
        json_parse_any: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_parse_any",
            &[Type::Any],
            Type::Any,
        ),
        json_parse_reviver: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_parse_reviver",
            &[Type::Any, Type::Any],
            Type::Any,
        ),
        json_stringify_full: declare_intrinsic(
            module,
            fn_table,
            "__torajs_anyv_json_stringify_full",
            &[Type::Any, Type::Any, Type::Str, Type::I64],
            Type::Str,
        ),
        json_stringify_value: declare_intrinsic(
            module,
            fn_table,
            "__torajs_anyv_json_stringify_value",
            &[Type::Any, Type::Str, Type::I64],
            Type::Str,
        ),
        json_stringify_keyed: declare_intrinsic(
            module,
            fn_table,
            "__torajs_anyv_json_stringify_keyed",
            &[Type::Any, Type::Str, Type::I64, Type::Str],
            Type::Str,
        ),
        json_is_raw_json: declare_intrinsic(
            module,
            fn_table,
            "__torajs_json_is_raw_json",
            &[Type::Any],
            Type::Any,
        ),
        ns_object_json: declare_intrinsic(
            module,
            fn_table,
            "__torajs_ns_object_json",
            &[],
            Type::Any,
        ),
    }
}

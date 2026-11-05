//! Pass 0 `declare_intrinsic` group: exotic-subclass substrate (RFC
//! 20260730-exotic-backed-class-instance blades 1-2).
//!
//! Per-builtin mint kernels (`class_tag` → boxed instance carrying
//! `FLAG_SUBCLASSED` + a blade-0 side-table entry; Array's also takes
//! an initial length) and the ctor-side one-argument `super(v)`
//! semantics kernels (`new Array(len)` length validation per
//! §23.1.2.1 / the wrapper ctors' `[[*Data]] = To*(v)` coercions).
//! Every operand and answer is any-world — subclass instances live in
//! the any world (dict-mode). Grows one mint + one super pair per tag
//! as blade 2 walks the remaining builtins.

use crate::ssa::id_hash::HashMap;

use crate::ssa::{FuncId, Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct ExoticSubclassIds {
    pub arr_subclass_alloc: FuncId,
    pub arr_subclass_super_len: FuncId,
    pub arr_subclass_super_elems: FuncId,
    pub number_wrapper_subclass_alloc: FuncId,
    pub string_wrapper_subclass_alloc: FuncId,
    pub boolean_wrapper_subclass_alloc: FuncId,
    pub function_subclass_alloc: FuncId,
    pub map_subclass_alloc: FuncId,
    pub set_subclass_alloc: FuncId,
    pub promise_subclass_alloc: FuncId,
    pub regex_subclass_alloc: FuncId,
    pub weakmap_subclass_alloc: FuncId,
    pub weakset_subclass_alloc: FuncId,
    pub date_subclass_alloc: FuncId,
    pub weakmap_subclass_super: FuncId,
    pub weakset_subclass_super: FuncId,
    pub weakref_subclass_alloc: FuncId,
    pub weakref_subclass_super: FuncId,
    pub finreg_subclass_alloc: FuncId,
    pub finreg_subclass_super: FuncId,
    pub date_subclass_super: FuncId,
    pub date_subclass_super_components: FuncId,
    pub number_wrapper_subclass_super: FuncId,
    pub map_subclass_super: FuncId,
    pub set_subclass_super: FuncId,
    pub promise_subclass_super: FuncId,
    pub regex_subclass_super: FuncId,
    /// §22.2.4.1 two-argument form: `super(pattern, flags)`.
    pub regex_subclass_super_flags: FuncId,
    pub string_wrapper_subclass_super: FuncId,
    pub boolean_wrapper_subclass_super: FuncId,
    /// Buffer-family blade — one mint + one super kernel shared by
    /// the eleven §23.2 kinds (the kind discriminant rides in as a
    /// constant on the mint; `super` re-reads it off the cell).
    pub typedarray_subclass_alloc: FuncId,
    pub typedarray_subclass_super: FuncId,
}

pub(crate) fn declare(
    module: &mut Module,
    fn_table: &mut HashMap<String, FuncId>,
) -> ExoticSubclassIds {
    let tag_only = &[Type::I64][..];
    let super_pair = &[Type::Any, Type::Any][..];
    // B6 刀 3 — the §23.1.2.1 any-tier kernel behind the typed
    // lowering's escape shapes (`from_mapfn_routes_kernel`); the
    // route resolves it by name off `fn_table`, so no struct slot.
    declare_intrinsic(
        module,
        fn_table,
        "__torajs_array_from_dyn",
        &[Type::Any, Type::Any, Type::Any][..],
        Type::Ptr,
    );
    // Rotation 371 — the builtin-heritage `super.m()` re-dispatch
    // (ssa_lower_call_super_builtin resolves it by name; no slot).
    declare_intrinsic(
        module,
        fn_table,
        "__torajs_super_builtin_method",
        &[Type::Any, Type::I64, Type::Ptr, Type::I64][..],
        Type::Any,
    );
    // Rotation 372 — the spread flavor (`super.has(...rest)`): argc
    // is a runtime fact read off the materialized Array<Any>.
    declare_intrinsic(
        module,
        fn_table,
        "__torajs_super_builtin_method_spread",
        &[Type::Any, Type::I64, Type::Ptr][..],
        Type::Any,
    );
    let d =
        |module: &mut Module,
         fn_table: &mut HashMap<String, FuncId>,
         name: &str,
         params: &[Type]| declare_intrinsic(module, fn_table, name, params, Type::Any);
    ExoticSubclassIds {
        arr_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_arr_subclass_alloc",
            &[Type::I64, Type::I64],
        ),
        arr_subclass_super_len: d(
            module,
            fn_table,
            "__torajs_arr_subclass_super_len",
            super_pair,
        ),
        arr_subclass_super_elems: d(
            module,
            fn_table,
            "__torajs_arr_subclass_super_elems",
            super_pair,
        ),
        number_wrapper_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_number_wrapper_subclass_alloc",
            tag_only,
        ),
        string_wrapper_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_string_wrapper_subclass_alloc",
            tag_only,
        ),
        boolean_wrapper_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_boolean_wrapper_subclass_alloc",
            tag_only,
        ),
        function_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_function_subclass_alloc",
            tag_only,
        ),
        map_subclass_alloc: d(module, fn_table, "__torajs_map_subclass_alloc", tag_only),
        set_subclass_alloc: d(module, fn_table, "__torajs_set_subclass_alloc", tag_only),
        promise_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_promise_subclass_alloc",
            tag_only,
        ),
        promise_subclass_super: d(
            module,
            fn_table,
            "__torajs_promise_subclass_super",
            super_pair,
        ),
        regex_subclass_alloc: d(module, fn_table, "__torajs_regex_subclass_alloc", tag_only),
        weakmap_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_weakmap_subclass_alloc",
            tag_only,
        ),
        weakset_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_weakset_subclass_alloc",
            tag_only,
        ),
        date_subclass_alloc: d(module, fn_table, "__torajs_date_subclass_alloc", tag_only),
        weakmap_subclass_super: d(
            module,
            fn_table,
            "__torajs_weakmap_subclass_super",
            super_pair,
        ),
        weakset_subclass_super: d(
            module,
            fn_table,
            "__torajs_weakset_subclass_super",
            super_pair,
        ),
        date_subclass_super: d(module, fn_table, "__torajs_date_subclass_super", super_pair),
        weakref_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_weakref_subclass_alloc",
            tag_only,
        ),
        weakref_subclass_super: d(
            module,
            fn_table,
            "__torajs_weakref_subclass_super",
            super_pair,
        ),
        finreg_subclass_alloc: d(module, fn_table, "__torajs_finreg_subclass_alloc", tag_only),
        finreg_subclass_super: d(
            module,
            fn_table,
            "__torajs_finreg_subclass_super",
            super_pair,
        ),
        date_subclass_super_components: d(
            module,
            fn_table,
            "__torajs_date_subclass_super_components",
            super_pair,
        ),
        regex_subclass_super: d(
            module,
            fn_table,
            "__torajs_regex_subclass_super",
            super_pair,
        ),
        regex_subclass_super_flags: d(
            module,
            fn_table,
            "__torajs_regex_subclass_super_flags",
            &[Type::Any, Type::Any, Type::Any],
        ),
        number_wrapper_subclass_super: d(
            module,
            fn_table,
            "__torajs_number_wrapper_subclass_super",
            super_pair,
        ),
        map_subclass_super: d(module, fn_table, "__torajs_map_subclass_super", super_pair),
        set_subclass_super: d(module, fn_table, "__torajs_set_subclass_super", super_pair),
        string_wrapper_subclass_super: d(
            module,
            fn_table,
            "__torajs_string_wrapper_subclass_super",
            super_pair,
        ),
        boolean_wrapper_subclass_super: d(
            module,
            fn_table,
            "__torajs_boolean_wrapper_subclass_super",
            super_pair,
        ),
        typedarray_subclass_alloc: d(
            module,
            fn_table,
            "__torajs_typedarray_subclass_alloc",
            &[Type::I64, Type::I64],
        ),
        typedarray_subclass_super: d(
            module,
            fn_table,
            "__torajs_typedarray_subclass_super",
            &[Type::Any, Type::Any, Type::Any, Type::Any],
        ),
    }
}

//! The `any`-slot pattern family: `String.prototype.replace` on a typed
//! string receiver whose pattern or replacement sits in an `any` slot.
//! Each entry is declared where its `RegexIds` field is filled, so the
//! declaration order (and every FuncId) is the same as when the three
//! calls sat inline in `declare`.

use crate::ssa::{FnTable, Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(super) fn replace_any_pattern(
    module: &mut Module,
    fn_table: &mut FnTable,
) -> crate::ssa::Kernel {
    declare_intrinsic(
        module,
        fn_table,
        "__torajs_str_replace_any_pattern",
        &[Type::Str, Type::Any, Type::Str, Type::I64],
        Type::Str,
    )
}

pub(super) fn replace_any_repl(module: &mut Module, fn_table: &mut FnTable) -> crate::ssa::Kernel {
    declare_intrinsic(
        module,
        fn_table,
        "__torajs_str_replace_any_repl",
        &[Type::Str, Type::Str, Type::Any, Type::I64],
        Type::Str,
    )
}

pub(super) fn replace_any_pattern_fn(
    module: &mut Module,
    fn_table: &mut FnTable,
) -> crate::ssa::Kernel {
    declare_intrinsic(
        module,
        fn_table,
        "__torajs_str_replace_any_pattern_fn",
        &[
            Type::Str,
            Type::Any,
            Type::Ptr,
            Type::I64,
            Type::I64,
            Type::I64,
            Type::I64,
        ],
        Type::Str,
    )
}

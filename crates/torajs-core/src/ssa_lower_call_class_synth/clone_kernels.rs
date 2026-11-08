//! The kernel calls behind the injected `structuredClone`
//! (`ast::injected_globals::structured_clone_src`), all in torajs-buffer:
//! `__torajs_view_extent(v)` answers 1 for a view whose length tracks
//! its buffer, 0 for a fixed-length one, -1 for a view out of bounds or
//! over a detached buffer, and -2 for a value that is no view;
//! `__torajs_number_data(v)` is a Number object's [[NumberData]] and
//! `__torajs_boolean_data(v)` a Boolean object's [[BooleanData]] as 1
//! or 0, read from the cell past any own or patched `valueOf`. Routed
//! here from the synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Each is declared only for a program that calls it, as every
//! declaration takes a module function index that later symbol names
//! spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers, in declaration order.
pub(crate) const VIEW_EXTENT: &str = "__torajs_view_extent";
pub(crate) const NUMBER_DATA: &str = "__torajs_number_data";
pub(crate) const BOOLEAN_DATA: &str = "__torajs_boolean_data";
const KERNELS: [&str; 3] = [VIEW_EXTENT, NUMBER_DATA, BOOLEAN_DATA];

/// The bit `name` takes in the set `declare` reads, or 0 when it is
/// none of these kernels.
pub(crate) fn bit(name: &str) -> u8 {
    KERNELS
        .iter()
        .position(|k| *k == name)
        .map_or(0, |i| 1 << i)
}

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (bit(name) != 0).then(|| T::Function(vec![T::Any], Box::new(T::Number)))
}

/// Declare the kernels whose bits are in `used`; the caller passes only
/// the ones the program names.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>, used: u8) {
    for (i, k) in KERNELS.iter().enumerate() {
        if used & (1 << i) != 0 {
            // the value borrowed; [[NumberData]] comes back as its bits
            declare_intrinsic(module, fn_table, k, &[Type::Any], Type::I64);
        }
    }
}

/// The argument goes in as a borrowed AnyValue; no kernel throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let [arg] = args else { return None };
    let pair = crate::ssa_lower_new::lower_borrowed_any_pair(ctx, std::slice::from_ref(arg));
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let mut v = ctx.f.append_inst(
        cur_block,
        InstKind::Call(f, vec![pair[0].0]),
        Type::I64,
        None,
    );
    if name == NUMBER_DATA {
        v = ctx.f.append_inst(
            cur_block,
            InstKind::BitCastI64ToF64(Operand::Value(v)),
            Type::F64,
            None,
        );
    }
    crate::ssa_lower_new::release_borrowed_any_pair(ctx, pair);
    Some(Operand::Value(v))
}

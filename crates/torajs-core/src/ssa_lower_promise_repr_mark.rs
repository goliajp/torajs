//! Promise value-repr stamping (RFC 20260720-anylane-promise-methods
//! knife 1) — the Promise mirror of [`crate::ssa_lower_arr_kind_mark`].
//!
//! A Promise cell's `value` slot is a repr-blind i64; the typed tier
//! reads it through statically-typed lowering, but the any-lane
//! `.then`/`.catch` bridge must box the settled value into an
//! AnyValue, which needs the storage form ON the cell. The SSA
//! `Type::Promise` is type-erased (no inner T — check.rs's
//! `Promise(Box<Type>)` erases here), so stamping at the box_to_any
//! boundary is impossible; instead MINT sites stamp, where the
//! resolved/rejected VALUE's static type fixes the form
//! (`Promise.resolve(v)` / `.reject(v)` lowering). Runtime-side value
//! sharing (`resolve_thenable`) copies the byte along.
//!
//! An unstamped cell (`REPR_UNSTAMPED` = the alloc default) keeps the
//! bridge's loud TypeError — a mint family not yet wired (combinator
//! results, chain results) degrades to today's behavior, never to a
//! silent mis-box.
//!
//! Codes mirror `torajs-promise/src/layout.rs::REPR_*` — must move in
//! lockstep.

use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// `__torajs_promise_alloc_fulfilled[_heap]_repr(value, repr)`: the
/// fulfilled allocators with the stamp folded in, one call per mint.
pub(crate) const ALLOC_FULFILLED_REPR: &str = "__torajs_promise_alloc_fulfilled_repr";
pub(crate) const ALLOC_FULFILLED_HEAP_REPR: &str = "__torajs_promise_alloc_fulfilled_heap_repr";

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    for name in [ALLOC_FULFILLED_REPR, ALLOC_FULFILLED_HEAP_REPR] {
        declare_intrinsic(
            module,
            fn_table,
            name,
            &[Type::I64, Type::I64],
            Type::Promise,
        );
    }
}

/// RFC 20260720-promise-any-cb knife 1 — bit 8 of the then/catch
/// kernels' `ret_repr` parameter: set when the handler's first
/// parameter is `any`, so the kernel boxes the settled value per the
/// source cell's repr stamp before invoking. Low byte stays the
/// return-repr code. Mirrors
/// `torajs-promise/src/then_box.rs::PARAM_ANY_FLAG` — must move in
/// lockstep.
pub(crate) const PARAM_ANY_FLAG: i64 = torajs_abi::promise::PARAM_ANY_FLAG;

/// Bits 16-23 of the same word — the handler's FIRST-PARAMETER repr,
/// for the mirror direction: a cell settled with an `any` handed to a
/// handler that declared a typed lane, which the kernel then unboxes.
/// Mirrors `torajs-promise/src/then_box.rs::PARAM_REPR_SHIFT` — must
/// move in lockstep.
pub(crate) const PARAM_REPR_SHIFT: i64 = torajs_abi::promise::PARAM_REPR_SHIFT;

/// Bit 9 of a then2 handler word — the handler operand is a closure
/// env block (not a bare fn address). Mirror:
/// `torajs-promise/src/then_two.rs::THEN2_CLOSURE_FLAG` — must move
/// in lockstep.
pub(crate) const THEN2_CLOSURE_FLAG: i64 = 512;

pub(crate) const REPR_I64: i64 = torajs_abi::promise::REPR_I64 as i64;
pub(crate) const REPR_F64: i64 = torajs_abi::promise::REPR_F64 as i64;
pub(crate) const REPR_BOOL: i64 = torajs_abi::promise::REPR_BOOL as i64;
pub(crate) const REPR_STR: i64 = torajs_abi::promise::REPR_STR as i64;
pub(crate) const REPR_HEAP: i64 = torajs_abi::promise::REPR_HEAP as i64;
pub(crate) const REPR_ANY: i64 = torajs_abi::promise::REPR_ANY as i64;
pub(crate) const REPR_VOID: i64 = torajs_abi::promise::REPR_VOID as i64;
pub(crate) const REPR_NULL: i64 = torajs_abi::promise::REPR_NULL as i64;
pub(crate) const REPR_SHAPED: i64 = torajs_abi::promise::REPR_SHAPED as i64;

/// The repr code for a mint-site value, given the STORED form the
/// mint lowering actually emits (not the surface arg type alone):
/// `stored_as_f64` is true when the site bitcasts to f64 bits (an F64
/// arg, or an I64 arg whose value slot is f64-widened), `is_null`
/// when the operand is the lowered `null` literal. Every refcounted
/// type is a heap pointer in the cell, so producers and readers both
/// take their stamp from here; `None` is left for the forms with no
/// cell representation (raw pointers, inline structs, fn values,
/// vectors).
pub(crate) fn promise_value_repr(arg_ty: &Type, stored_as_f64: bool, is_null: bool) -> Option<i64> {
    if is_null {
        return Some(REPR_NULL);
    }
    if stored_as_f64 {
        return Some(REPR_F64);
    }
    match arg_ty {
        Type::I64 | Type::I32 => Some(REPR_I64),
        Type::F64 => Some(REPR_F64),
        Type::Bool => Some(REPR_BOOL),
        Type::Str => Some(REPR_STR),
        Type::Any => Some(REPR_ANY),
        Type::Void => Some(REPR_VOID),
        Type::Substr
        | Type::Obj(_)
        | Type::Arr(_)
        | Type::Closure(_)
        | Type::RegExp
        | Type::Date
        | Type::Symbol
        | Type::Promise => Some(REPR_HEAP),
        t if t.is_refcounted() => Some(REPR_HEAP),
        _ => None,
    }
}

/// Does a cell stamped `repr` own a reference to its value — the
/// `value_is_heap` flag a mint site passes its allocator? The runtime
/// answers the same question off the stamp when it settles a cell
/// itself (`torajs-promise` `then_box.rs`, `frame.rs`,
/// `combinator_allsettled.rs`), and teardown and the await rejection
/// exit read the flag back, so a stamp and its flag must never
/// disagree. Must move in lockstep with those three sites.
pub(crate) fn cell_owns_value(repr: Option<i64>) -> bool {
    matches!(repr, Some(REPR_STR | REPR_HEAP | REPR_ANY))
}

impl LowerCtx<'_> {
    /// Append the `__torajs_promise_stamp_repr(p, repr)` call on the
    /// freshly-minted cell.
    pub(crate) fn emit_promise_stamp_repr(&mut self, promise: &Operand, repr: i64) {
        self.f.append_void(
            self.cur_block,
            InstKind::call(
                self.intrinsics.promise_stamp_repr,
                vec![*promise, Operand::ConstI64(repr)],
            ),
        );
    }

    /// Mint a fulfilled cell holding `value` (i64-packed; a heap value
    /// hands its reference over) already stamped `repr`.
    pub(crate) fn emit_promise_alloc_fulfilled_repr(
        &mut self,
        value: Operand,
        is_heap: bool,
        repr: i64,
    ) -> Operand {
        let name = if is_heap {
            ALLOC_FULFILLED_HEAP_REPR
        } else {
            ALLOC_FULFILLED_REPR
        };
        let v = self.f.append_inst(
            self.cur_block,
            InstKind::Call(
                self.fn_table
                    .kernel(name)
                    .expect("declared with its kernel")
                    .into(),
                vec![value, Operand::ConstI64(repr)],
            ),
            Type::Promise,
            None,
        );
        Operand::Value(v)
    }
}

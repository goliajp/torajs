//! Pass 0 `declare_intrinsic` group: the kernels of the two lanes that
//! hold a regex match as spans on the stack — the exec-record lane
//! (`ssa_lower_exec_record`) and the replace-inline lane
//! (`ssa_lower_call_str_regex_emit::replace_inline`).
//!
//! - `regex_exec_span(re, subject, out, n_slots) -> hit` — one exec
//!   whose result is written as UTF-16 spans into the caller's stack
//!   record instead of a match array; lastIndex effects and the
//!   frozen-lastIndex TypeError are `regex_exec`'s, so the call is
//!   followed by a throw check.
//! - `str_group_span(subject, start, end) -> Str` — the string value
//!   of one span: a fresh Str of the subject's code units, or the Str
//!   `undefined` sentinel for a group that did not participate.
//! - `num_parse_int_span(subject, start, end, radix) -> F64` —
//!   `parseInt` of that same value read in place, no Str cut.
//! - `regex_replace_iter_init(iter, re, subject)` /
//!   `_next(iter, out, n_slots) -> hit` / `_close(iter)` — the
//!   replace-callback walk driven one match at a time; `init` may
//!   record the frozen-lastIndex TypeError, so it is followed by a
//!   throw check. The `_walk` triple is the same walk guarded per a
//!   mode word (`init_walk(iter, re, subject, mode)`), and
//!   `str_replace_regex_fn_walk` / `str_replace_all_regex_fn_walk` the
//!   kernel lane's guarded entries, the unguarded ones' arguments plus
//!   the mode.
//! - `str_append_substr(a, view) -> Str` — `a ++ view` consuming `a`,
//!   the walk's output builder; `str_alloc_capacity(cap) -> Str` is
//!   the empty cell it starts from.
//! - `str_assign_view(old, view) -> Str` — a string slot overwritten
//!   by a view, consuming the slot's old value: the view's copy lands
//!   in the old cell when nobody else holds it.

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ExecRecordIds {
    pub regex_exec_span: Kernel,
    pub str_group_span: Kernel,
    pub num_parse_int_span: Kernel,
    pub regex_replace_iter_init: Kernel,
    pub regex_replace_iter_next: Kernel,
    pub regex_replace_iter_close: Kernel,
    pub regex_replace_iter_init_walk: Kernel,
    pub regex_replace_iter_next_walk: Kernel,
    pub regex_replace_iter_close_walk: Kernel,
    pub str_replace_regex_fn_walk: Kernel,
    pub str_replace_all_regex_fn_walk: Kernel,
    pub str_append_substr: Kernel,
    pub str_alloc_capacity: Kernel,
    pub str_assign_view: Kernel,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> ExecRecordIds {
    macro_rules! decl {
        ($name:literal, [$($param:ident),*], $ret:ident) => {
            declare_intrinsic(module, fn_table, $name, &[$(Type::$param),*], Type::$ret)
        };
    }
    ExecRecordIds {
        regex_exec_span: decl!("__torajs_regex_exec_span", [RegExp, Str, Ptr, I64], I64),
        str_group_span: decl!("__torajs_str_group_span", [Str, I64, I64], Str),
        num_parse_int_span: decl!("__torajs_num_parse_int_span", [Str, I64, I64, I64], F64),
        regex_replace_iter_init: decl!(
            "__torajs_regex_replace_iter_init",
            [Ptr, RegExp, Str],
            Void
        ),
        regex_replace_iter_next: decl!("__torajs_regex_replace_iter_next", [Ptr, Ptr, I64], I64),
        regex_replace_iter_close: decl!("__torajs_regex_replace_iter_close", [Ptr], Void),
        regex_replace_iter_init_walk: decl!(
            "__torajs_regex_replace_iter_init_walk",
            [Ptr, RegExp, Str, I64],
            Void
        ),
        regex_replace_iter_next_walk: decl!(
            "__torajs_regex_replace_iter_next_walk",
            [Ptr, Ptr, I64],
            I64
        ),
        regex_replace_iter_close_walk: decl!("__torajs_regex_replace_iter_close_walk", [Ptr], Void),
        str_replace_regex_fn_walk: decl!(
            "__torajs_str_replace_regex_fn_walk",
            [Str, RegExp, Ptr, I64, I64, I64],
            Str
        ),
        str_replace_all_regex_fn_walk: decl!(
            "__torajs_str_replace_all_regex_fn_walk",
            [Str, RegExp, Ptr, I64, I64, I64],
            Str
        ),
        str_append_substr: decl!("__torajs_str_append_substr", [Str, Ptr], Str),
        str_alloc_capacity: decl!("__torajs_str_alloc_capacity", [I64], Str),
        str_assign_view: decl!("__torajs_str_assign_view", [Str, Ptr], Str),
    }
}

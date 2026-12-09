//! The inline sites of [`super::inline_sites`] as code: each call one
//! of them recognizes, opened at the site.

use super::inline_sites::{promise_then_emit, str_append_substr_emit, str_assign_view_emit};

/// Open an inline site at a call that saves `saves` around it: a cell
/// allocation or free served by the thread cache, an append that lands
/// in the accumulator's slack (a short literal or a substring), a view
/// copied over a string slot's old cell, a push
/// into spare capacity, a `then` on a pending promise, a substring or
/// promise release that only takes a count off. Each arm stores and
/// reloads `saves` on its own slow path; the short-literal append puts
/// that path in `tail`.
pub(super) fn try_emit_saved(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<crate::reloc::AsmReloc>,
    func: &torajs_core::ssa::Function,
    (inst, saves): (&torajs_core::ssa::Inst, &[(crate::reg::Reg, u32)]),
    alloc: &crate::regalloc::Assignment,
    facts: &super::ModuleFacts,
    tail: &mut super::cold_tail::ColdTail,
) -> bool {
    let sites = facts.inline;
    sites
        .cells
        .is_some_and(|c| super::cell_emit::try_emit(bytes, relocs, inst, alloc, saves, c))
        || sites.str_append.is_some_and(|op| {
            super::str_append_emit::try_emit(bytes, relocs, (inst, saves), alloc, op, tail)
        })
        || sites.str_append_substr.is_some_and(|op| {
            str_append_substr_emit::try_emit(bytes, relocs, inst, alloc, saves, op)
        })
        || sites
            .str_assign_view
            .is_some_and(|op| str_assign_view_emit::try_emit(bytes, relocs, inst, alloc, saves, op))
        || super::arr_push_emit::try_emit(bytes, relocs, func, inst, alloc, saves, facts)
        || sites.substr_drop.is_some_and(|op| {
            super::substr_drop_emit::try_emit(bytes, relocs, inst, alloc, saves, op)
        })
        || promise_then_emit::try_emit(bytes, relocs, inst, alloc, saves, facts)
}

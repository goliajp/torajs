//! The intrinsic calls `compile` opens inline.

use torajs_core::ssa::{InstKind, Module};

pub(crate) mod promise_then;
pub(crate) mod str_append_substr;
pub(crate) mod str_assign_view;

use super::arr_push::ArrPush;
use super::substr_drop::SubstrDrop;
use super::{CellOps, StrAppendLit};
use promise_then::PromiseThen;
use str_append_substr::StrAppendSubstr;
use str_assign_view::StrAssignView;

/// The intrinsics whose calls `compile` opens inline: an inline arm
/// that does the common case and a slow arm that makes the call. The
/// allocator and the emitter both read it: it decides which call
/// sites are rare.
#[derive(Debug, Clone, Copy, Default)]
pub struct InlineSites {
    /// Object-cell allocation and free ([`CellOps`]).
    pub(crate) cells: Option<CellOps>,
    /// Short-literal append ([`StrAppendLit`]).
    pub(crate) str_append: Option<StrAppendLit>,
    /// Substring append ([`StrAppendSubstr`]).
    pub(crate) str_append_substr: Option<StrAppendSubstr>,
    /// Stack view stored into a string slot ([`StrAssignView`]).
    pub(crate) str_assign_view: Option<StrAssignView>,
    /// Substring release ([`SubstrDrop`]).
    pub(crate) substr_drop: Option<SubstrDrop>,
    /// Typed array push ([`ArrPush`]).
    pub(crate) arr_push: Option<ArrPush>,
    /// Plain-handler `then` on a pending source ([`PromiseThen`]).
    pub(crate) promise_then: Option<PromiseThen>,
}

impl InlineSites {
    pub fn of_module(module: &Module) -> InlineSites {
        InlineSites {
            cells: CellOps::of_module(module),
            str_append: StrAppendLit::of_module(module),
            str_append_substr: StrAppendSubstr::of_module(module),
            str_assign_view: StrAssignView::of_module(module),
            substr_drop: SubstrDrop::of_module(module),
            arr_push: ArrPush::of_module(module),
            promise_then: PromiseThen::of_module(module),
        }
    }

    /// Whether the call `kind` is a substring append or store opened
    /// inline whose field loads take a spilled view at frame offset
    /// `slot` straight off SP.
    pub(crate) fn folds_substr_view(self, kind: &InstKind, slot: u32) -> bool {
        (self.str_append_substr.is_some_and(|s| s.matches(kind))
            || self.str_assign_view.is_some_and(|s| s.matches(kind)))
            && slot <= str_append_substr::VIEW_REACH
    }

    /// Whether the call `kind` is an append or a view store opened
    /// inline, whose fast arm leaves the cell (its first operand) as the
    /// result: a move unless the two share a register.
    pub(crate) fn appends_in_place(self, kind: &InstKind) -> bool {
        self.str_append.is_some_and(|s| s.literal(kind).is_some())
            || self.str_append_substr.is_some_and(|s| s.matches(kind))
            || self.str_assign_view.is_some_and(|s| s.matches(kind))
    }

    /// Whether the call `kind` reaches its `bl` only on a slow arm.
    pub(crate) fn opens_inline(self, kind: &InstKind) -> bool {
        self.cells.is_some_and(|c| c.inline_class(kind).is_some())
            || self.str_append.is_some_and(|s| s.literal(kind).is_some())
            || self.str_append_substr.is_some_and(|s| s.matches(kind))
            || self.str_assign_view.is_some_and(|s| s.matches(kind))
            || self.substr_drop.is_some_and(|d| d.matches(kind))
            || self.arr_push.is_some_and(|p| p.matches(kind))
            || self.promise_then.is_some_and(|t| t.matches(kind))
    }
}

/// Every declaration the code generator looks up by name, to recognize
/// the calls it emits inline; a module may drop declarations nothing
/// names before compiling, and keeps these.
pub const LOOKED_UP_BY_NAME: [&str; 12] = [
    super::arr_push::PUSH_NAMES[0],
    super::arr_push::PUSH_NAMES[1],
    super::throw_reg::THROW_TAKE,
    super::substr_drop::SUBSTR_DROP_NAME,
    super::cell::ALLOC_NAME,
    super::cell::FREE_NAME,
    super::str_append::APPEND_LIT_NAME,
    str_append_substr::APPEND_SUBSTR_NAME,
    str_assign_view::ASSIGN_VIEW_NAME,
    promise_then::THEN_NAMES[0].0,
    promise_then::THEN_NAMES[1].0,
    super::sibcall::ARITH_PAIR,
];

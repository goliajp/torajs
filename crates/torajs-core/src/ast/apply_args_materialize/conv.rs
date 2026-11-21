//! The per-param conversion plan and how one function's plan is
//! applied: its guard block and its parameter patches.

use super::ExprId;
use crate::ast::type_ann::kw;

/// Per-param conversion plan, shared by the FnDecl and ArrowFn walks.
pub(super) enum Conv {
    /// The `any` / unannotated lane, and a nullable typed slot (which
    /// holds `undefined` as it is): guard only, param keeps its name.
    Any(ExprId),
    /// Scalar-typed lane: rename the param to a `__dflt_<name>` `any`
    /// carrier, guard the carrier, then `var <name>: <ann> = carrier`.
    TypedNarrow(ExprId, String),
    /// A construct factory's copy of a parameter its constructor
    /// guards: no guard, an `any` slot padded with `undefined`.
    Relay,
}

/// Apply one patch list to a params slice (shared FnDecl / ArrowFn
/// mutate tail). The param's default becomes the undefined literal —
/// arity bookkeeping and the pad table stay live, the padded value is
/// now scope-free. An unannotated param becomes `any` EXPLICITLY: the
/// conversion's whole premise is that the slot carries the undefined
/// box the pad sends and then whatever the guard assigns — leaving
/// the ann empty let downstream inference type the slot off the
/// padded undefined (Ptr) and reject the body's reads (`x[0]` on Ptr
/// — the cluster-`values` fixture shape). A TypedNarrow patch renames
/// to the carrier and widens the slot to `any` (the body's typed
/// reads come from the spliced `var`).
pub(super) fn patch_params(
    params: &mut [crate::ast::Param],
    pads: Vec<(usize, ExprId, Option<String>)>,
) {
    for (pi, pad, carrier) in pads {
        params[pi].default = Some(pad);
        if let Some(carrier) = carrier {
            params[pi].name = carrier;
            params[pi].type_ann = Some(kw::any());
        } else if params[pi].type_ann.is_none() {
            params[pi].type_ann = Some(kw::any());
        }
    }
}

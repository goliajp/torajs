//! The per-param conversion plan and how one function's plan is
//! applied: its guard block and its parameter patches.

use super::{Ast, Expr, ExprId, Stmt, build_default_guard};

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

/// Param patch entries: `(param index, pad ExprId, TypedNarrow
/// carrier name)`.
type ParamPads = Vec<(usize, ExprId, Option<String>)>;

/// Build one fn's guard block and param patch list from its sorted
/// conversion plan. Guards run in PARAM ORDER with each TypedNarrow
/// param's `var` immediately after its guard, so a later default
/// reading an earlier param (`(x: number = 1, y: number = x)`) sees
/// the NARROWED typed local, per §9.2 ordering; a body `var` of the
/// same name redeclares it and starts from its value (§10.2.11).
pub(super) fn build_guards_and_pads(
    ast: &mut Ast,
    conv: Vec<(usize, String, Conv)>,
) -> (Vec<Stmt>, ParamPads) {
    let mut guards: Vec<Stmt> = Vec::new();
    let mut pads: ParamPads = Vec::new();
    for (pi, name, kind) in conv {
        let pad_undef = ast.add_expr(Expr::Ident("undefined".into()));
        match kind {
            Conv::Any(d) => {
                guards.push(build_default_guard(ast, &name, d));
                pads.push((pi, pad_undef, None));
            }
            Conv::TypedNarrow(d, ann) => {
                let carrier = format!("__dflt_{name}");
                guards.push(build_default_guard(ast, &carrier, d));
                let init = ast.add_expr(Expr::Ident(carrier.clone()));
                guards.push(Stmt::LetDecl {
                    mutable: true,
                    name,
                    type_ann: Some(ann),
                    init,
                    is_var: true,
                });
                pads.push((pi, pad_undef, Some(carrier)));
            }
            // the carrier spelling of the param's own name keeps it
            // and widens the slot to `any`
            Conv::Relay => pads.push((pi, pad_undef, Some(name))),
        }
    }
    (guards, pads)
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
            params[pi].type_ann = Some("any".to_string());
        } else if params[pi].type_ann.is_none() {
            params[pi].type_ann = Some("any".to_string());
        }
    }
}

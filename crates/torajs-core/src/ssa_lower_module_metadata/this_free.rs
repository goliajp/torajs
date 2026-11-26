//! Which class-member bodies a runtime bare call may run through the
//! boxed adapter with a NULL receiver.

use std::collections::HashMap;

use crate::ssa::{self, Module, Type};
use crate::ssa_lower_module_metadata_methods::OwnMethods;

pub(super) fn collect_this_free_fids(
    ast: &crate::ast::Ast,
    module: &Module,
    own_methods: &OwnMethods,
    boxed_entries: &HashMap<ssa::FuncId, (ssa::FuncId, ssa::SigId)>,
) -> std::collections::HashSet<ssa::FuncId> {
    // S2.38 — `__cm_` bodies proven safe to run through the boxed
    // adapter with a NULL receiver: (1) the body never observes its
    // receiver param, and (2) the adapter-visible argument surface
    // is lossless — every user param is `Any`, `F64` or `Str` (the
    // adapter keeps an undefined argv box as the slot's own undefined
    // sentinel; an I64 / Bool slot would make it 0 / false instead of
    // ES's undefined) and none carries a default (defaults are
    // caller-side injected, which a runtime bare call bypasses —
    // trading the loud TypeError for a silent wrong answer is
    // forbidden). A generator-method forwarder feeds `__this` into
    // the `__Gen%*` factory, so it stays receiver-bound naturally.
    // Per-param default verdicts, positionally aligned with the
    // FnDecl's params: None = no default, Some(true) = a literal the
    // adapter substitutes itself (S2.39 — Number / Bool, plus the
    // `undefined` literal V2b's materialize pass leaves behind: the
    // real default now lives as a body-head guard that fires on the
    // undefined argv a bare call sends, so runtime dispatch is
    // exactly as correct as a padded site), Some(false) = an
    // expression default only caller-side injection can evaluate.
    let fn_dflt_verdicts: std::collections::HashMap<&str, Vec<Option<bool>>> = ast
        .stmts
        .iter()
        .filter_map(|s| match s {
            crate::ast::Stmt::FnDecl { name, params, .. } => Some((
                name.as_str(),
                params
                    .iter()
                    .map(|p| {
                        p.default.map(|d| match ast.get_expr(d) {
                            crate::ast::Expr::Number(_) | crate::ast::Expr::Bool(_) => true,
                            crate::ast::Expr::Ident(n) if n == "undefined" => true,
                            _ => false,
                        })
                    })
                    .collect(),
            )),
            _ => None,
        })
        .collect();
    let this_free_fids: std::collections::HashSet<ssa::FuncId> = own_methods
        .values()
        .flatten()
        .filter(|(_, fid, twin)| {
            // A boolean / integer slot is lossless once a twin with an
            // adapter stands behind it: the mono adapter tests the
            // slot and hands an undefined one to the twin.
            let twin_backed = twin.is_some_and(|t| boxed_entries.contains_key(&t));
            let f = &module.funcs[fid.0 as usize];
            let Some(verdicts) = fn_dflt_verdicts.get(f.name.as_str()) else {
                return false;
            };
            // An argv-face method carries the synthetic
            // `__torajs_argv` right after `__this` (since S1-T2 the
            // argc rides the hidden sig slot instead of an injected
            // param). The adapter feeds both directly (they never
            // consume argv positions), so a bare call can't poison
            // them with an undefined box — the audit skips them;
            // only the real user slots are examined. Two counts:
            // `f` is the SSA function, whose sig carries the hidden
            // I64 `__torajs_argc` at position 1; `verdicts` aligns
            // with the AST param list, which never sees that slot.
            let (ssa_skip, ast_skip) = if ast.method_argv_fns.contains(f.name.as_str()) {
                (3, 2)
            } else {
                (1, 1)
            };
            crate::ssa_lower_module_metadata_methods::fn_ignores_receiver(f)
                && f.params.len() == verdicts.len() + (ssa_skip - ast_skip)
                && f.params[ssa_skip..]
                    .iter()
                    .zip(&verdicts[ast_skip..])
                    .all(|(&p, v)| {
                        let ty = &f.values[p.0 as usize].ty;
                        match v {
                            // No default: the slot must carry an
                            // undefined argv box through losslessly.
                            None => {
                                matches!(ty, Type::Any | Type::F64 | Type::Str)
                                    || (twin_backed
                                        && matches!(ty, Type::Bool | Type::I64 | Type::I32))
                            }
                            // Adapter-substituted literal: the undefined
                            // case never reaches the typed unbox, so any
                            // scalar slot is safe.
                            Some(true) => matches!(
                                ty,
                                Type::Any | Type::I64 | Type::I32 | Type::F64 | Type::Bool
                            ),
                            // Expression default: a runtime bare call
                            // bypasses caller-side injection — refuse.
                            Some(false) => false,
                        }
                    })
        })
        .map(|(_, fid, _)| *fid)
        .collect();
    this_free_fids
}

//! Pass 1.5 (K.3) — registration of top-level data globals, plus the
//! localize gate that keeps main-only bindings out of the global
//! space.
//!
//! A top-level `let X: T = init` whose type annotation parses to a
//! primitive Copy type (I64 / F64 / Bool / I32) and whose initializer
//! is NOT a literal becomes a real data global slot — readable and
//! writable from named-fn bodies via `GlobalRef + Load` / `+ Store`.
//!
//! Skipped (still scope to implicit main as a local):
//!   - literal-init forms (`const X = 42`) — the K.1 inline-literal
//!     fallback path is faster and doesn't need a slot.
//!   - missing type annotation without a named-fn reader — `let Y =
//!     computeValue()` without `: T` keeps the K.1 behavior of being a
//!     main-fn local (named-fn read errors with "unknown ident"). A
//!     binding a named fn reads takes the slot of the spelling the
//!     checker registered it from (`Checker::global_spellings`).
//!   - annotated primitive bindings that NO named-fn body references
//!     (the localize gate) — the slot exists solely for named-fn
//!     visibility, so a main-only binding keeps the local home and
//!     the slot-promotion family dissolves it into registers.
//!   - mutable refcount-typed annotations (Arr / Obj) — hidden
//!     mutation through method calls (`xs.push(v)`) would need
//!     writeback to the slot (K.6, not yet landed).

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId, GenericStructDecls, PropKey, Stmt, type_ann::kw};
use crate::ssa::Type;

mod gate;
mod slot_ann;
pub(crate) mod var_seed;
mod write_through;
use gate::{mutable_promotes, slot_type_supported, stays_main_local};
use slot_ann::slot_ty_from_ann;
pub(crate) use write_through::init_is_static_string_split;

/// `global_spellings` is the checker's record of the annotation spelling
/// each un-annotated binding registered from (`Checker::global_spellings`);
/// the slot parses the identical string.
#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_toplevel_globals(
    ast: &Ast,
    cell_fns: &HashSet<&str>,
    expr_types: &HashMap<ExprId, crate::check::Type>,
    global_spellings: &HashMap<String, String>,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    fn_sigs: &mut crate::ssa::FnSigs,
    generic_struct_decls: &GenericStructDecls,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut crate::ssa_lower_parse_type::InstMemo,
    num_f64_slots: &crate::num_width::WidthTable,
) -> HashMap<String, Type> {
    let binding_refs = crate::ast_refs::toplevel_binding_refs(ast);
    // A binding a namespace object names ahead of its declaration is
    // read through a cell over its slot (`ns_live_exports`), so it
    // needs a slot even when every direct read could inline it.
    let ns_live = crate::ast_refs::ns_live_exports(ast);
    let mut globals: HashMap<String, Type> = HashMap::new();
    let widened = crate::let_widen::collect_cross_type_widen_inits(ast, Some(expr_types));
    let degraded = crate::dynobj_degrade::collect_dynobj_degraded_inits(ast);
    // Multi-flattened walk (rotation 230) — the same flat view the
    // checker's pass_2 walks.
    for stmt in crate::ast::toplevel_stmts_flat(ast) {
        if let Stmt::LetDecl {
            name,
            init,
            type_ann,
            mutable,
            is_var: false,
        } = stmt
        {
            // Number / Bool literal init stays on the K.1 fast path —
            // those are Copy types so inlining the constant at every
            // read is free. String literal init must go through the
            // globals path: K.1's fallback emits a fresh
            // `__torajs_str_alloc` per read site, which leaks one
            // alloc per read (uncovered by `m-oo-04-static`'s leak
            // audit — `Counter.label !== "ctr"` was paying a fresh
            // alloc on the LHS at every comparison).
            let init_is_inline_literal =
                matches!(ast.get_expr(*init), Expr::Number(_) | Expr::Bool(_));
            // V3-18 m1.h.26 — only the IMMUTABLE inline-literal case
            // can be inlined at every read. Mutable globals (e.g.
            // static class fields like `Counter.value = 0`) need a
            // real slot so writes have somewhere to land. Chunk 809 —
            // an `any`-annotated binding never takes the inline fast
            // path: the checker registers it Any (annotation wins),
            // so named-fn reads expect a boxed slot, not a folded
            // scalar.
            // A candidate's binding initialized at its import takes
            // that store in a slot (reads may still fold the literal).
            if init_is_inline_literal
                && !*mutable
                && type_ann.as_deref() != Some(kw::ANY)
                && !ns_live.contains(name)
                && !ast.deferred_inits.contains_key(name)
            {
                continue;
            }
            // Slot type. With an annotation, parse it; without one,
            // parse the spelling the checker registered the binding
            // from. Both answer `None` for shapes that keep the K.1
            // main-local behavior. An initializer whose own layout
            // carries accessor slots keeps that layout; the annotation
            // only gated admission in the checker
            // (`check_accessor_objlit_slot`). Parsing it here would
            // hand the global a data field where the value has a
            // getter closure, so such a binding takes the spelling
            // path the same literal takes unannotated.
            //
            // The parse decides, not the annotation's presence: only
            // an `Obj` / `Arr` slot denotes a concrete LAYOUT that a
            // literal's accessor slots can conflict with. An `any`
            // annotation is a box whose dynamic member lane serves
            // accessors already — and setting it aside here loses the
            // global entirely (`const t: any = { get then() { … } }`
            // became `unknown ident t`, which the conformance gate
            // caught and no probe would have).
            let mut from_spelling = |written: Option<&str>| {
                let (ann, written) = match written {
                    Some(ann) => (ann, true),
                    None => (global_spellings.get(name)?.as_str(), false),
                };
                slot_ty_from_ann(
                    ann,
                    written,
                    name,
                    *init,
                    ast,
                    (cell_fns, &globals),
                    (&degraded, &widened),
                    expr_types,
                    aliases,
                    arr_layouts,
                    fn_sigs,
                    generic_struct_decls,
                    struct_layouts,
                    inst_memo,
                    num_f64_slots,
                )
            };
            let slot_ty = match type_ann {
                Some(ann) => {
                    let annotated = from_spelling(Some(ann));
                    let accessor_layout = matches!(annotated, Some(Type::Obj(_) | Type::Arr(_)))
                        && expr_types.get(init).is_some_and(
                            crate::check_accessor_objlit_slot::layout_carries_accessor,
                        );
                    if accessor_layout {
                        from_spelling(None)
                    } else {
                        annotated
                    }
                }
                None => from_spelling(None),
            };
            let Some(ty) = slot_ty else {
                continue;
            };
            let ty = match type_ann {
                Some(ann) => crate::check_stmt_let_decl::any_layout_slot::value_repr(
                    &ty,
                    (Some(ann.as_str()), *init),
                    ast,
                    expr_types,
                    widened.contains(init),
                    arr_layouts,
                )
                .unwrap_or(ty),
                None if var_seed::asserted_stays_boxed(ast, expr_types, arr_layouts, *init, ty)
                    || var_seed::asserted_holds_box(ast, expr_types, *init, ty) =>
                {
                    Type::Any
                }
                None => ty,
            };
            // RFC 20260912-global-var-cell — a script's top-level `var`
            // is the global object's property over the same storage,
            // and the cell that makes it so needs a stable address.
            // Only the `any` slot — what every hoisted `var` is — takes
            // the global home unconditionally. A typed escape-hatch
            // `var` (`var log: string[] = []`) keeps the gates below:
            // promoting one with no named-fn reader moves it onto the
            // global lane whose member-call lane does not carry it
            // (rotation 514's finding; the first gate of 636 put
            // `log.push` on "value is not a function"), so those bind
            // only when the checker promotes them anyway.
            if ast.script_global_var_names.contains_key(name) && ty == Type::Any {
                globals.insert(name.clone(), ty);
                continue;
            }
            // A static field whose class object's entry is a cell over
            // its slot needs the slot at a stable address.
            if ast.static_field_cell_slots.contains(name)
                && crate::ssa_lower_stmt_let_decl_global::global_cell_kind(&ty).is_some()
            {
                globals.insert(name.clone(), ty);
                continue;
            }
            if stays_main_local(&ty, name, &binding_refs) {
                continue;
            }
            if !slot_type_supported(&ty, name, &binding_refs, ast) {
                continue;
            }
            // A `const` container localizes on the same terms as a
            // `let` one: with no named-fn reader the main-local home
            // already owns its drop, and the global home made every
            // hot-loop `xs.push` / `xs[i]` a GlobalRef load the push-
            // loop lane and the element-interval analysis do not see
            // through (`const xs: number[] = []` ran generic-id-1m at
            // 3.8x the `let` spelling). Str stays global: a literal
            // init would fall to the per-read K.1 re-alloc above.
            let gated = *mutable || !matches!(ty, Type::Str);
            if gated && ty.is_refcounted() && !mutable_promotes(&ty, name, &binding_refs) {
                continue;
            }
            globals.insert(name.clone(), ty);
        }
    }
    globals
}

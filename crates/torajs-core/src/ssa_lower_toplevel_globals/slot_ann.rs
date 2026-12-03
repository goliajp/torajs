//! The slot type of a top-level binding read off its annotation, moved
//! out of [`super`] whole.

use std::collections::{HashMap, HashSet};

use super::write_through::{binding_written_through, init_is_static_string_split};
use crate::ast::type_ann::{fnsig, kw};
use crate::ast::{Ast, Expr, ExprId, GenericStructDecls, PropKey};
use crate::num_width::SlotKey;
use crate::ssa::Type;
use crate::ssa_lower::parse_type;

/// Slot type for a top-level binding from an annotation spelling —
/// `written` in the source, or synthesized by the checker
/// (`Checker::global_spellings`). `None` keeps the binding main-local.
///
/// A synthesized fn spelling widens by the slot's own key, not by the
/// spelling's nominal class: with no annotation written, the binding
/// never joined that class — its widths live on the slot key's
/// `__ret` / `__p{i}` projections, glued to the lifted fn's keys by
/// the let site's `fn_value_flow`. Querying the class would answer
/// stale parse widths, and the env-first CallIndirect would read a
/// floated callee's d0 ret off x0. A synthesized spelling also comes
/// from an ALIAS of a lifted arrow (`const c = k`), which holds the
/// same env cell the arrow mints and takes the same Closure slot.
///
/// W4 — container elem widths come from the alias-class table (same
/// consult as the fn-local let site).
///
/// RFC 20260709-closure-global chunk 1 — a fn-type annotation parses
/// to FnSig (direct-dispatch repr), but the global slot holds Closure
/// values (lifted arrows mint env cells), so re-repr over the same
/// interned sig (struct-field `__cls` precedent). The re-repr only
/// fires when the init IS a lifted arrow (`Expr::Closure` — every
/// arrow lifts to it regardless of capture count since
/// P3.closure-in-struct-field): only that shape mints the fresh env
/// cell K.4 requires. A named-fn reference init
/// (`const f: (x)=>y = take`) lowers to a borrow-shaped FnAddr and
/// must keep the main-local home (the fn_addr_let lane handles it);
/// wrapping it in a forwarder env is the RFC's chunk-4 station.
/// A variadic ann parses to Closure already (the boxed dual entry
/// lives in the env cell) and takes the global home on the same
/// terms — its calls route off `Ast::variadic_value_bindings`. It
/// keeps the lifted-arrow condition for the same reason the re-repr
/// above does: only that init shape mints the env cell K.4 needs.
#[allow(clippy::too_many_arguments)]
pub(super) fn slot_ty_from_ann(
    ann: &str,
    written: bool,
    name: &str,
    init: ExprId,
    ast: &Ast,
    (cell_fns, globals): (&HashSet<&str>, &HashMap<String, Type>),
    (degraded, widened): (&HashSet<ExprId>, &HashSet<ExprId>),
    expr_types: &HashMap<ExprId, crate::check::Type>,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    fn_sigs: &mut crate::ssa::FnSigs,
    generic_struct_decls: &GenericStructDecls,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut crate::ssa_lower_parse_type::InstMemo,
    num_f64_slots: &crate::num_width::WidthTable,
) -> Option<Type> {
    let parsed = parse_type(
        Some(ann),
        aliases,
        arr_layouts,
        fn_sigs,
        generic_struct_decls,
        struct_layouts,
        inst_memo,
    );
    let key = SlotKey::Global(name.to_string());
    let parsed = if !written && matches!(parsed, Type::FnSig(_) | Type::Closure(_)) {
        crate::ssa_lower_container_width::widen_fn_sig_by_key(
            parsed,
            &key,
            num_f64_slots,
            arr_layouts,
            struct_layouts,
            fn_sigs,
        )
    } else {
        crate::ssa_lower_container_width::widen_container_ty(
            parsed,
            Some(ann),
            &key,
            num_f64_slots,
            arr_layouts,
            struct_layouts,
            fn_sigs,
        )
    };
    // Rotation 357 — the arrow probe peels `as` casts (`(<arrow>) as
    // any` is the probe-abi1 shape): the cast is a value-layer
    // pass-through, so the init still mints the env cell a FnSig
    // slot would dispatch as a raw code address (RFC
    // 20260810-indirect-argc-abi L3b ③).
    let mut peeled = init;
    while let Expr::As { expr, .. } = ast.get_expr(peeled) {
        peeled = *expr;
    }
    let init_is_lifted_arrow = matches!(ast.get_expr(peeled), Expr::Closure { .. });
    let closure_shaped = init_holds_cell(
        ast,
        peeled,
        (written, ann),
        (cell_fns, globals),
        (degraded, widened),
    ) || crate::ssa_lower_stmt_let_decl_method_value::ns_static_value_id(
        ast, expr_types, peeled,
    )
    .is_some();
    // K.4's global-init store lane has no Any→Closure conversion
    if matches!(parsed, Type::FnSig(_))
        && !init_is_lifted_arrow
        && init_is_any_cell(expr_types, ast, init)
    {
        let held = (ann, written, init, widened.contains(&init));
        return any_cell_slot(&parsed, held, ast, expr_types, arr_layouts);
    }
    let parsed = match parsed {
        t @ Type::FnSig(_) if !fnsig::has_rest(ann) && closure_shaped => {
            crate::ssa_lower_parse_fn_type::closure_repr(t)
        }
        Type::Closure(sig) if fnsig::has_rest(ann) && closure_shaped => Type::Closure(sig),
        // An ALIAS of a lifted-arrow binding carries the same env
        // cell the arrow itself mints, so it takes the same slot —
        // `const gb: (...xs: number[]) => number = ga` was "unknown
        // function `gb`" from a named-fn body because the binding
        // never promoted. Resolved through the one-hop spelling that
        // types an UNannotated alias, so the annotated and the bare
        // form of the same line agree.
        Type::Closure(sig)
            if fnsig::has_rest(ann)
                && crate::ast_refs::closure_alias_fn_canon(ast, peeled).is_some() =>
        {
            Type::Closure(sig)
        }
        Type::Closure(_) if fnsig::has_rest(ann) => return None,
        // `const a: string[] = s.split(" ")` — the annotation spells
        // Arr<Str>, but the init the K.4 lane will store is what
        // `lower_split` answers for a statically-string separator:
        // an array of Substr VIEWS (the split block's inline cells).
        // Typing the slot by the annotation made every Arr<Str>-
        // dispatched reader (join / JSON.stringify / for-of / .at /
        // HOF callbacks) decode a 32-byte view as an owned Str and
        // print its parent pointer as text. Same move as the
        // FnSig→Closure arm above: the slot takes the representation
        // the init actually produces. `let` never reached here (it is
        // not promoted) and was always right.
        Type::Arr(aid)
            if arr_layouts[aid.0 as usize] == Type::Str
                && init_is_static_string_split(peeled, ast, expr_types) =>
        {
            // Written through (push / sort / a[i] = v / …): an
            // Arr<Substr> slot cannot take an owned Str, and keeping
            // the annotation's Arr<Str> is the original bug (views in
            // a Str-typed slot). Neither layout is right for a global
            // — so it is not promoted, and stays the main-local the
            // `let` spelling already is.
            if binding_written_through(ast, name) {
                return None;
            }
            Type::Arr(crate::ssa_lower::intern_arr_layout(
                arr_layouts,
                Type::Substr,
            ))
        }
        t => t,
    };
    Some(
        if ann == kw::NUMBER
            && parsed == Type::I64
            && num_f64_slots.slot_is_f64(&SlotKey::Global(name.to_string()))
        {
            Type::F64
        } else {
            parsed
        },
    )
}

/// An init the checker types `any` (an any-bound ident, an any member
/// read), or a class method read as a value whatever face the checker
/// gives it, alone or as an arm of a choice: either carries a cell.
fn init_is_any_cell(
    expr_types: &HashMap<ExprId, crate::check::Type>,
    ast: &Ast,
    init: ExprId,
) -> bool {
    matches!(expr_types.get(&init), Some(crate::check::Type::Any))
        || crate::check_type_of_call::fn_face::has_method_value_arm(expr_types, ast, init)
}

/// The slot of a function-annotated binding (`parsed`, a FnSig) whose
/// init [`init_is_any_cell`] answers for. One that holds the box its
/// `any` init reads or a call answers (`any_layout_slot::value_repr`,
/// the checker's `holds_any`) takes an `any` slot, as the fn-local lane
/// binds it, and its calls ride the any lane. Any other stays main-local
/// (`None`), where the fn-local let lane converts (`initial_let_ty`
/// mirror); a named-fn read of it is the recorded unknown-ident
/// limitation.
fn any_cell_slot(
    parsed: &Type,
    (ann, written, init, widened): (&str, bool, ExprId, bool),
    ast: &Ast,
    expr_types: &HashMap<ExprId, crate::check::Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
) -> Option<Type> {
    let held = crate::check_stmt_let_decl::any_layout_slot::value_repr(
        parsed,
        (Some(ann), init),
        ast,
        expr_types,
        widened,
        arr_layouts,
    );
    (written && held == Some(Type::Any)).then_some(Type::Any)
}

/// Does the init `peeled` (its `as` casts peeled off) hand the slot an
/// env cell: a lifted arrow, a call to a user fn returning an env cell
/// (`= mk(1)`), a read of an env cell field (`= src.g`), an alias of a
/// lifted arrow or of a closure global, a choice among cells that spell
/// the written annotation, or a `null` / `undefined`?
fn init_holds_cell(
    ast: &Ast,
    peeled: ExprId,
    (written, ann): (bool, &str),
    (cell_fns, globals): (&HashSet<&str>, &HashMap<String, Type>),
    (degraded, widened): (&HashSet<ExprId>, &HashSet<ExprId>),
) -> bool {
    let init_is_lifted_arrow = matches!(ast.get_expr(peeled), Expr::Closure { .. });
    // a call to a user fn returning an env cell (`= mk(1)`) or a read
    // of an env cell field (`= src.g`) holds that cell too
    let calls_cell_fn = matches!(ast.get_expr(peeled), Expr::Call { callee, .. }
        if matches!(ast.get_expr(*callee), Expr::Ident(f) if cell_fns.contains(f.as_str())));
    // a `null` / `undefined` init leaves nothing to dispatch directly,
    // so a code-address slot buys nothing (both slots spell `undefined`
    // with the same generic cell)
    let nullish = matches!(ast.get_expr(peeled), Expr::Null)
        || matches!(ast.get_expr(peeled), Expr::Ident(n) if n == "undefined");
    // an alias of a binding whose slot already holds a cell
    // (`const h: H | undefined = g` with `g` a closure global) reads
    // that cell, which a FnSig slot would call as a code address
    let cell_alias = matches!(ast.get_expr(peeled), Expr::Ident(n)
        if matches!(globals.get(n), Some(Type::Closure(_))));
    init_is_lifted_arrow
        || nullish
        || cell_alias
        || calls_cell_fn
        || crate::ast_refs::closure_field_read_ann(ast, peeled, degraded, widened).is_some()
        || (!written && crate::ast_refs::closure_alias_fn_canon(ast, peeled).is_some())
        || (written
            && crate::ast_refs::cell_choice_fn_canon(ast, peeled).is_some_and(|c| c == ann.trim()))
}

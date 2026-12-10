//! A typed `var` a dynamic import candidate initializes at its import
//! ([`crate::ast::Ast::var_undef_seeded`]). §16.2.1.6.4 binds the name to
//! undefined when the module is instantiated; the slot is the data
//! global the reading function reaches, and a pointer-shaped width
//! spells undefined with its immortal sentinel cell. So the slot holds
//! that cell from the first instruction of `main` until the declaration
//! stores over it (a fresh store: the cell is never released), and every
//! body takes the binding as one that may hold it — the three-state
//! `typeof` / print / concatenation / member-read lanes the other
//! sentinel-carrying bindings use.
//!
//! A slot whose width has no sentinel is not seeded here: a `number` or
//! `boolean` `var` answers through its import's counter at the reads
//! instead (`ns_tdz_flag::dyn_init`).

use crate::ast::{Expr, ExprId, type_ann::marker};
use crate::ssa::GlobalTarget;
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The seeded names whose data-global slot has a sentinel, sorted so the
/// prologue is the same from build to build.
fn seeded(ctx: &LowerCtx<'_>) -> Vec<(String, Type)> {
    let mut v: Vec<(String, Type)> = ctx
        .ast
        .var_undef_seeded
        .iter()
        .filter_map(|n| {
            let ty = *ctx.globals.get(n)?;
            crate::ssa_lower_binop_null_undef::undef_cell_sym(ty)?;
            Some((n.clone(), ty))
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// `main`'s prologue: each seeded slot takes its width's undefined cell.
pub(crate) fn seed_slots(ctx: &mut LowerCtx<'_>) {
    for (name, ty) in seeded(ctx) {
        let Some(cell) = ctx.str_undef_sentinel_for(ty) else {
            continue;
        };
        let ptr = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::GlobalRef(GlobalTarget::Data(ctx.globals.id(&name))),
            Type::Ptr,
            None,
        );
        ctx.f
            .append_void(ctx.cur_block, InstKind::Store(cell, Operand::Value(ptr), 0));
    }
}

/// A body reads a seeded slot, and a slot an assertion out of `any`
/// initializes, as one that may hold the sentinel, unless one of its
/// own bindings shadows the name.
pub(crate) fn register(ctx: &mut LowerCtx<'_>) {
    for (name, ty) in seeded(ctx) {
        if ctx.locals.contains_key(&name) {
            continue;
        }
        match ty {
            Type::Str => ctx.nullable_str_lets.insert(name),
            Type::Substr => ctx.undefable_substr_lets.insert(name),
            t if t.spells_undef_with_generic_cell() || matches!(t, Type::FnSig(_)) => {
                ctx.undefable_heap_lets.insert(name)
            }
            _ => false,
        };
    }
    for name in ctx.proofs.asserted_from_any() {
        if !ctx.locals.contains_key(name)
            && ctx
                .globals
                .get(name)
                .is_some_and(|t| t.spells_undef_with_generic_cell())
        {
            ctx.undefable_heap_lets.insert(name.clone());
        }
    }
}

/// The top-level bindings whose initializer asserts an `any` value
/// into a pointer-shaped type (`const m = u as Map<K, V>`). The slot
/// holds the type's undefined cell when the value is `undefined`
/// (`ssa_lower_stmt_let_decl_global::asserted_any_into_heap`), and the
/// checker types every read as the asserted type.
pub(crate) fn asserted_from_any(
    ast: &crate::ast::Ast,
    expr_types: &std::collections::HashMap<ExprId, crate::check::Type>,
) -> std::collections::HashSet<String> {
    let asserts = |init: ExprId| {
        matches!(ast.get_expr(init), Expr::As { expr, .. }
        if matches!(expr_types.get(expr), Some(crate::check::Type::Any))
            && expr_types.get(&init).is_some_and(
                crate::ssa_lower_nullable_guard::spells_undef_with_generic_cell,
            ))
    };
    (crate::ast::toplevel_stmts_flat(ast).into_iter())
        .map(|s| match s {
            crate::ast::Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            s => s,
        })
        .filter_map(|s| match s {
            crate::ast::Stmt::LetDecl { name, init, .. } if asserts(*init) => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// The type an un-annotated top-level binding's initializer asserts an
/// `any` value into, when that is an object or array layout
/// (`const f = raw as Foo`, `JSON.parse(s) as Foo[]`).
pub(crate) fn asserted_layout_ann(
    ast: &crate::ast::Ast,
    expr_types: &std::collections::HashMap<ExprId, crate::check::Type>,
    init: ExprId,
    slot: Type,
) -> Option<String> {
    let Expr::As { expr, ty_ann } = ast.get_expr(init) else {
        return None;
    };
    (!marker::is_nonnull(ty_ann)
        && matches!(slot, Type::Obj(_) | Type::Arr(_))
        && matches!(expr_types.get(expr), Some(crate::check::Type::Any)))
    .then(|| ty_ann.clone())
}

/// Whether the top-level binding's slot `slot`, a heap type, holds the
/// box its initializer `init` asserts out of `any` (`u as Map<K, V>`):
/// the checker typed the assertion `any` (`Checker::held_cast`), so
/// the binding holds whatever `u` holds, as the same declaration with
/// that annotation does (`any_layout_slot::value_repr`).
pub(crate) fn asserted_holds_box(
    ast: &crate::ast::Ast,
    expr_types: &std::collections::HashMap<ExprId, crate::check::Type>,
    init: ExprId,
    slot: Type,
) -> bool {
    let any = Some(&crate::check::Type::Any);
    crate::check_stmt_let_decl::held_any::family::heap_slot(&slot)
        && expr_types.get(&init) == any
        && matches!(ast.get_expr(init), Expr::As { expr, .. } if expr_types.get(expr) == any)
}

/// Whether such a binding's slot holds the `any` box rather than the
/// layout. A copy into the layout would detach the binding from writes
/// through the value's other holders (`raw.v = 9` is visible through
/// `f`), so only a value nothing else holds (`JSON.parse(s) as Foo[]`,
/// [`crate::ssa_lower_any_cast::asserted::fresh_value`]) is cast into an
/// object layout, or an array of object or scalar elements decoded, at
/// the store, where the copy is unobservable. Any other object stays
/// boxed, as the same declaration's local binding does, and its reads
/// take the any lane. An array assertion of any value but a decoder
/// call's (`any_layout_slot::any_arr_cast`) is boxed too, since the
/// value may be no array at all; a fresh array of other elements keeps
/// the box.
pub(crate) fn asserted_stays_boxed(
    ast: &crate::ast::Ast,
    expr_types: &std::collections::HashMap<ExprId, crate::check::Type>,
    arr_layouts: &crate::ssa::ArrLayouts,
    init: ExprId,
    slot: Type,
) -> bool {
    if asserted_layout_ann(ast, expr_types, init, slot).is_none() {
        return false;
    }
    let fresh = crate::ssa_lower_any_cast::asserted::fresh_value(ast, init);
    let (mut elem, mut depth) = (slot, 0);
    while let Type::Arr(id) = elem {
        (elem, depth) = (arr_layouts[id.0 as usize], depth + 1);
    }
    let scalar = matches!(
        elem,
        Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Str
    );
    match slot {
        Type::Obj(_) => !fresh,
        _ if crate::check_stmt_let_decl::any_layout_slot::any_arr_cast(init, ast, expr_types) => {
            true
        }
        _ => fresh && !(matches!(elem, Type::Obj(_)) || scalar && depth == 1),
    }
}

/// A read of a seeded slot, which may be holding the sentinel: the
/// ToString lanes that test a pointer-shaped value for absence ask this
/// beside the checker's `T | null` answer.
pub(crate) fn reads_seeded(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    matches!(ctx.ast.get_expr(eid), Expr::Ident(n)
        if ctx.ast.var_undef_seeded.contains(n) && !ctx.locals.contains_key(n))
}

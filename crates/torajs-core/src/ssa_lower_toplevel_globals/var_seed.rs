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

use crate::ast::{Expr, ExprId};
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
        let ptr = ctx
            .f
            .append_inst(ctx.cur_block, InstKind::GlobalRef(name), Type::Ptr, None);
        ctx.f
            .append_void(ctx.cur_block, InstKind::Store(cell, Operand::Value(ptr), 0));
    }
}

/// A body reads a seeded slot as one that may hold the sentinel, unless
/// one of its own bindings shadows the name.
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
}

/// A read of a seeded slot, which may be holding the sentinel: the
/// ToString lanes that test a pointer-shaped value for absence ask this
/// beside the checker's `T | null` answer.
pub(crate) fn reads_seeded(ctx: &LowerCtx<'_>, eid: ExprId) -> bool {
    matches!(ctx.ast.get_expr(eid), Expr::Ident(n)
        if ctx.ast.var_undef_seeded.contains(n) && !ctx.locals.contains_key(n))
}

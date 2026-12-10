//! `--cfg torajs_slot_census`: for every `let` the checker registers and
//! the lowering then binds, whether the checker's answer for the binding
//! (its type, and whether it holds the binding as an `any` box) agrees
//! with the slot the lowering gives it. Compiled into diagnostic builds
//! only; a build without the cfg carries none of it.
//!
//! Lines go to stderr, naming the source `TORAJS_SLOT_CENSUS_SRC` gives
//! (`-` when unset). One per binding the lowering binds:
//! `TORAJS_SLOT_BINDING\t<src>\t<name>\t<checker type>\t<held>\t<slot>\t<ann|unann>\t<nullable|plain>\t<init shape>\t<global|main|local>`,
//! and one more for each disagreement within the layout family:
//! `TORAJS_SLOT_MISMATCH\t<src>\t<name>\t<checker type>\t<slot>@<global|local>/<ann|unann>\t<rule>\t<init shape>`.
//! Rule `L`: the checker's type, `Nullable` stripped, is a struct, class,
//! function or array, it does not hold the binding, and the slot is
//! `any`. Rule `R`: the checker answers `any` or holds the binding, and
//! the slot is an object, array, closure or function signature. A type
//! outside the layout family is boxed in an `any` slot by design and is
//! no disagreement.
//!
//! Not seen: a local a generator or async body lifts into a class field
//! (it is no `let` by the time it is lowered), the types of the
//! closure-hoist table, and a dynamic-import candidate's global
//! initialization, which the lowering runs without passing the
//! declaration. A binding whose initializer the lowering reaches under
//! another expression id (a monomorphized clone) reads `-` for the
//! checker's columns.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type as T};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

struct Checked {
    name: String,
    ty: T,
    held: bool,
    nullable: bool,
    shape: &'static str,
}

thread_local! {
    static CHECKED: RefCell<HashMap<ExprId, Checked>> = RefCell::new(HashMap::new());
}

/// What the checker answered for the binding `name` initialized by
/// `init`: its type `ty` after widening, `declared` before it, and
/// whether it holds the binding as an `any` box.
#[cold]
#[inline(never)]
pub(crate) fn note_checked(
    checker: &Checker,
    ast: &Ast,
    (name, init): (&str, ExprId),
    (ty, declared): (&T, &T),
    held: bool,
) {
    let shape = match ast.get_expr(init) {
        Expr::As { expr, .. } if checker.expr_types.get(expr) == Some(&T::Any) => "as-any",
        Expr::As { .. } => "as",
        _ => "other",
    };
    let checked = Checked {
        name: name.to_string(),
        ty: ty.clone(),
        held,
        nullable: matches!(declared, T::Nullable(..)),
        shape,
    };
    CHECKED.with(|m| m.borrow_mut().insert(init, checked));
}

/// The slot the lowering just bound `name` with, compared against the
/// checker's answer for the same initializer.
#[cold]
#[inline(never)]
pub(crate) fn note_slot(ctx: &LowerCtx<'_>, name: &str, ann: Option<&String>, init: ExprId) {
    let (slot, site) = match crate::ssa_lower_stmt_let_decl_global::global_home(ctx, name) {
        Some(ty) => (ty, "global"),
        None => match ctx.locals.get(name) {
            Some(l) if ctx.is_main_fn => (l.ty, "main"),
            Some(l) => (l.ty, "local"),
            None => return,
        },
    };
    let src = std::env::var("TORAJS_SLOT_CENSUS_SRC").unwrap_or_else(|_| "-".into());
    let ann = if ann.is_some() { "ann" } else { "unann" };
    CHECKED.with(|m| {
        let m = m.borrow();
        let Some(c) = m.get(&init).filter(|c| c.name == name) else {
            eprintln!("TORAJS_SLOT_BINDING\t{src}\t{name}\t-\t-\t{slot:?}\t{ann}\t-\t-\t{site}");
            return;
        };
        let ty = short(&c.ty);
        let nullable = if c.nullable { "nullable" } else { "plain" };
        eprintln!(
            "TORAJS_SLOT_BINDING\t{src}\t{name}\t{ty}\t{}\t{slot:?}\t{ann}\t{nullable}\t{}\t{site}",
            c.held, c.shape
        );
        if let Some(rule) = rule(c, slot) {
            let site = if site == "global" { "global" } else { "local" };
            eprintln!(
                "TORAJS_SLOT_MISMATCH\t{src}\t{name}\t{ty}\t{slot:?}@{site}/{ann}\t{rule}\t{}",
                c.shape
            );
        }
    });
}

fn rule(c: &Checked, slot: Type) -> Option<&'static str> {
    let mut face = &c.ty;
    while let T::Nullable(t, _) = face {
        face = t;
    }
    let layout_face = matches!(
        face,
        T::Struct(_) | T::ClassRef(_) | T::Function(..) | T::Array(_)
    );
    let layout_slot = matches!(
        slot,
        Type::Obj(_) | Type::Arr(_) | Type::Closure(_) | Type::FnSig(_)
    );
    if layout_face && !c.held && slot == Type::Any {
        Some("L")
    } else if (c.ty == T::Any || c.held) && layout_slot {
        Some("R")
    } else {
        None
    }
}

fn short(ty: &T) -> String {
    let s = format!("{ty:?}").replace(['\t', '\n'], " ");
    match s.char_indices().nth(160) {
        Some((end, _)) => format!("{}…", &s[..end]),
        None => s,
    }
}

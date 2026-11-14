//! An object type annotation over an object that holds `any` where the
//! annotation types a field.
//!
//! `const q: { b: { k: number } } = h` with `h: { b: any }` binds `h` as
//! it is (§14.3.1.2 converts nothing), so `q` is `h`. A binding at the
//! annotation's layout read the box `h.b` holds as a struct pointer, so
//! the binding holds the box from its declaration instead, as one
//! initialized with an `any` value does (`check_stmt_let_decl::held_any`):
//! its members are read by name, and the annotation stays its type for
//! the TypeScript rules. A fresh object or array literal stores each
//! member into the annotation's layout, and is not marked.
//!
//! The mark is the widen set, keyed by the initializer, so the checker
//! and the lowering read one answer. The type tables are built only
//! for an initializer whose type holds `any` in a field.

use std::cell::OnceCell;
use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;
use crate::check_assignable::hidden_any::{hides_typed_any_in, holds_any_field};
use crate::check_pipeline::{TypeAliasTables, collect_type_alias_tables};

/// Whether a binding annotated `ann` holds the object `init` hands it
/// as a box.
pub(super) fn widens(
    ast: &Ast,
    tables: &OnceCell<TypeAliasTables>,
    (ann, init): (&str, ExprId),
    types: &HashMap<ExprId, Type>,
) -> bool {
    let Some(from) = types.get(&init) else {
        return false;
    };
    if !holds_any_field(from)
        || matches!(ast.get_expr(init), Expr::ObjectLit { .. } | Expr::Array(_))
    {
        return false;
    }
    let t = tables.get_or_init(|| collect_type_alias_tables(ast));
    let (aliases, generics) = (&t.aliases, &t.generic_alias_decls);
    crate::check_type_ann::resolve_type_ann_decl(ann, aliases, &[], generics)
        .is_some_and(|to| hides_typed_any_in((&t.class_structs, aliases, generics), &to, from))
}

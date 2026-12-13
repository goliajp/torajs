//! The annotations a type alias stands for: an array alias's element,
//! and the annotation an alias chain ends at.

use crate::ast::type_ann::nullish::strip_nullish;
use crate::ast::type_ann::{alias, array};
use crate::ast::{Ast, Stmt};

/// The element annotation of the array annotation `ann` (`T[]`,
/// `Array<T>` or `ReadonlyArray<T>`, either one `| undefined`, or a
/// type alias of one).
pub(crate) fn elem_ann(ast: &Ast, ann: &str) -> Option<String> {
    let ann = unalias(ast, ann);
    let elem =
        array::array_elem_spelled(ann).or_else(|| array::generic_args(ann, "ReadonlyArray"))?;
    Some(elem.trim().to_string())
}

/// The annotation `ann` spells, `| null` / `| undefined` stripped and
/// every non-generic type alias it is followed to (`type M = L`).
pub(crate) fn unalias<'a>(ast: &'a Ast, ann: &'a str) -> &'a str {
    let mut ann = strip_nullish(ann).trim();
    let mut seen: Vec<&str> = Vec::new();
    while let Some(target) = alias_decl_target(ast, ann)
        && !seen.contains(&ann)
    {
        seen.push(ann);
        ann = strip_nullish(target).trim();
    }
    ann
}

/// The annotation the non-generic type alias `name` stands for
/// (`type L = T[]`).
fn alias_decl_target<'a>(ast: &'a Ast, name: &str) -> Option<&'a str> {
    if !(name.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$') {
        return None;
    }
    ast.stmts.iter().find_map(|s| match s {
        Stmt::TypeDecl {
            name: n,
            type_params,
            fields,
            ..
        } if n == name && type_params.is_empty() => alias::alias_target(fields),
        _ => None,
    })
}

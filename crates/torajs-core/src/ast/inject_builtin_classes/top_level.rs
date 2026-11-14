//! The names a program declares at its module top level.

use crate::ast::{Ast, Stmt};

/// Does the program declare `name` at module top level itself? The
/// injection has always stepped aside for a user `class Error`, but
/// it asked only about `ClassDecl` — so a program binding the name
/// with `function` / `let` / `const` / `var` got the injected class
/// spliced in AHEAD of its own declaration, and every `new <name>()`
/// in the file built the intrinsic instead of the thing the program
/// wrote. Silently, because the two answer to the same name: only an
/// identity comparison tells them apart, which is precisely what
/// test262's `harness/assert-throws-custom-typeerror` does.
///
/// Module top level is the whole question. A declaration nested in a
/// function body shadows only inside that body, and the injected
/// class is still what the outer scope must resolve to.
pub(super) fn declares(ast: &Ast, name: &str) -> bool {
    first(&ast.stmts, &|n| n == name).is_some()
}

/// The first name `stmts` declare at their own level that `want` takes.
/// A `Multi` (a destructuring, or a declaration of several names) shares
/// that level, so the names it binds are declared there too.
pub(super) fn first<'a>(stmts: &'a [Stmt], want: &impl Fn(&str) -> bool) -> Option<&'a str> {
    stmts.iter().find_map(|s| match s {
        Stmt::ClassDecl { name, .. }
        | Stmt::FnDecl { name, .. }
        | Stmt::LetDecl { name, .. }
        | Stmt::UsingDecl { name, .. } => want(name).then_some(name.as_str()),
        Stmt::Multi(inner) => first(inner, want),
        _ => None,
    })
}

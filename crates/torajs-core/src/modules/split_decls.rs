//! A module's multi-name and destructuring declarations, cut into one
//! top-level statement per piece when the module loads (the entry's,
//! when the program requests a module at all).
//!
//! The parser keeps `let a = 1, b = a + 1;` and `const [c, d] = src;`
//! as one `Multi`, because a statement position holds one statement.
//! At a module's top level the pieces already sit in their final scope
//! and order, so cutting them apart changes nothing the module does.
//! Every lane of the import walk decides per declared name: which
//! request wants it, which export face and namespace field it takes,
//! whether the census renames it, whether its initialization waits for
//! an `import()`. A `Multi` answered none of those, so its bindings
//! were missing from the importer. Each binding the program wrote
//! becomes its own declaration, still under `export` when the
//! statement was exported (§16.2.3: every declarator is one of the
//! module's exported names); the temporaries and the default guards the
//! destructuring desugar added become plain top-level statements, which
//! land the way a module's own unexported statements do.

use crate::ast::source_dunder_idents::is_program_binding;
use crate::ast::{Ast, Stmt};

use super::inject_export::{decl_name, declares_written};

/// `section` with every declaring `Multi` at its top level, exported or
/// not, cut into its pieces.
pub(super) fn split_declarations(ast: &Ast, section: Vec<Stmt>) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(section.len());
    for mut s in section {
        match &mut s {
            Stmt::Multi(pieces) if cuts(ast, pieces) => {
                let pieces = std::mem::take(pieces);
                push_pieces(ast, pieces, None, &mut out);
            }
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } if matches!(inner.as_ref(), Stmt::Multi(pieces) if cuts(ast, pieces)) => {
                let Stmt::Multi(pieces) = inner.as_mut() else {
                    unreachable!("split_declarations: matched a Multi above")
                };
                let pieces = std::mem::take(pieces);
                push_pieces(ast, pieces, Some(&s), &mut out);
            }
            _ => out.push(s),
        }
    }
    out
}

/// A `Multi` that declares a name the program wrote. A `using` or
/// ambient list stays whole: a `using` disposal belongs to the
/// statement it came from, an ambient name to no evaluation.
fn cuts(ast: &Ast, pieces: &[Stmt]) -> bool {
    declares_written(ast, pieces)
        && !pieces
            .iter()
            .any(|p| matches!(p, Stmt::UsingDecl { .. } | Stmt::AmbientDecl { .. }))
}

/// Each piece in source order; a written binding goes back under the
/// `export` shell it came from, if any.
fn push_pieces(ast: &Ast, pieces: Vec<Stmt>, shell: Option<&Stmt>, out: &mut Vec<Stmt>) {
    for piece in pieces {
        match piece {
            Stmt::Multi(inner) if cuts(ast, &inner) => push_pieces(ast, inner, shell, out),
            piece => match shell {
                Some(shell) if decl_name(&piece).is_some_and(|n| is_program_binding(ast, &n)) => {
                    let mut wrapped = shell.clone();
                    if let Stmt::ExportDecl { inner, .. } = &mut wrapped {
                        *inner = Some(Box::new(piece));
                    }
                    out.push(wrapped);
                }
                _ => out.push(piece),
            },
        }
    }
}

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
use crate::ast::{Ast, Expr, Stmt};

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

/// An imported module's `section` [`split_declarations`], and each
/// top-level `var` declaration of a name an earlier top-level `var` of
/// the module declared turned into what it does: an assignment of its
/// initializer, or nothing (§14.3.2: the binding is the one
/// VarDeclaredNames already holds). Every lane of the walk then sees
/// one declaration per `var` name, so a module that only an `import()`
/// or an `import defer` evaluates still initializes it where its body
/// runs.
pub(super) fn split_module_declarations(ast: &mut Ast, section: Vec<Stmt>) -> Vec<Stmt> {
    let section = split_declarations(ast, section);
    let mut vars: Vec<String> = Vec::new();
    let mut out = Vec::with_capacity(section.len());
    for s in section {
        let decl = match &s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            other => other,
        };
        let Stmt::LetDecl {
            name,
            init,
            is_var: true,
            ..
        } = decl
        else {
            out.push(s);
            continue;
        };
        if !vars.contains(name) {
            vars.push(name.clone());
            out.push(s);
        } else if !matches!(ast.get_expr(*init), Expr::Uninit) {
            let (name, value) = (name.clone(), *init);
            let target = ast.add_expr(Expr::Ident(name));
            out.push(Stmt::Expr(ast.add_expr(Expr::Assign { target, value })));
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

#[cfg(test)]
mod tests {
    use crate::ast::Stmt;

    #[test]
    fn a_repeated_var_becomes_its_assignment() {
        let src = "var a = 1;\nexport var b = 2;\nvar a = 3;\nvar b;\nconsole.log(a);\n";
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let stmts = std::mem::take(&mut ast.stmts);
        let section = super::split_module_declarations(&mut ast, stmts);
        assert_eq!(section.len(), 4);
        assert!(matches!(section[2], Stmt::Expr(_)));
        assert!(crate::modules::dyn_body::splits::splits(
            &ast, &section, true
        ));
    }
}

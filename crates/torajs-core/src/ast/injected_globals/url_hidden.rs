//! The hidden bindings the `url` module reads the global `URL` and
//! `URLSearchParams` through (`const __url_URL = __URL`), which the
//! injection binds to the class it injects.
//!
//! A program that imports the class by name (`import { URL } from
//! "node:url"`) gets the module's holder landed under the name it asked
//! for, `const URL = __URL`. That alias is dropped and the class is
//! injected under its own name, so the imported class is the global
//! one, and what tells the injected class apart (its name, its helpers)
//! holds for it too. A program with a declaration of its own by that
//! name and a read of the hidden binding (the class imported under
//! another name) is left with the binding unresolved.

use super::super::{Ast, Expr, Stmt};
use super::url::{NAME, PARAMS};

/// The binding the `url` module reads `URL` through.
pub(crate) const HIDDEN: &str = "__URL";
/// The binding it reads `URLSearchParams` through.
pub(crate) const HIDDEN_PARAMS: &str = "__URLSearchParams";

/// Whether `name` is one of the hidden bindings: a read of one has no
/// effect, as the injection binds it ahead of every statement.
pub(crate) fn is_hidden(name: &str) -> bool {
    name == HIDDEN || name == HIDDEN_PARAMS
}

/// Which of the two hidden bindings the program reads, once each alias
/// of one landed under the class's own name is dropped.
pub(super) fn take_aliases(ast: &mut Ast) -> (bool, bool) {
    let reads = |n: &str| (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(i) if i == n));
    let (url, params) = (reads(HIDDEN), reads(HIDDEN_PARAMS));
    if url || params {
        let mut stmts = std::mem::take(&mut ast.stmts);
        drop_aliases(ast, &mut stmts);
        ast.stmts = stmts;
    }
    (url, params)
}

fn drop_aliases(ast: &Ast, stmts: &mut Vec<Stmt>) {
    stmts.retain_mut(|s| match s {
        Stmt::Multi(inner) => {
            drop_aliases(ast, inner);
            true
        }
        Stmt::LetDecl {
            name,
            init,
            mutable: false,
            is_var: false,
            ..
        } => {
            !matches!(
                (name.as_str(), ast.get_expr(*init)),
                (NAME, Expr::Ident(h)) if h == HIDDEN
            ) && !matches!(
                (name.as_str(), ast.get_expr(*init)),
                (PARAMS, Expr::Ident(h)) if h == HIDDEN_PARAMS
            )
        }
        _ => true,
    });
}

/// The statement binding the hidden binding of the class `class` to it.
pub(super) fn holder(class: &str) -> String {
    let hidden = if class == NAME { HIDDEN } else { HIDDEN_PARAMS };
    format!("const {hidden} = {class};\n")
}

#[cfg(test)]
mod tests {
    use crate::ast::toplevel_binds;
    use crate::{lexer, parser};

    fn injected(src: &str) -> crate::ast::Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast = parser::parse(src, &tokens).expect("parses");
        crate::ast::injected_globals::inject_web_globals(&mut ast);
        ast
    }

    #[test]
    fn an_alias_of_the_hidden_binding_is_the_class_itself() {
        let ast = injected("const URL = __URL;\nconsole.log(new URL(\"a:b\").href);\n");
        assert!(toplevel_binds(&ast, "__URL_href"));
        assert!(toplevel_binds(&ast, "__URL"));
        assert!(!toplevel_binds(&ast, "URLSearchParams"));
        let ast = injected("const URLSearchParams = __URLSearchParams;\nconsole.log(1);\n");
        assert!(toplevel_binds(&ast, "__URLSearchParams"));
        assert!(!toplevel_binds(&ast, "__URL"));
        // under another name the class is still the global one
        let ast = injected("const U = __URL;\nconsole.log(U);\n");
        assert!(toplevel_binds(&ast, "U") && toplevel_binds(&ast, "__URL"));
    }

    #[test]
    fn no_hidden_read_injects_nothing_hidden() {
        let ast = injected("console.log(new URL(\"a:b\").href);\n");
        assert!(!toplevel_binds(&ast, "__URL"));
        let ast = injected("console.log(1);\n");
        assert!(!toplevel_binds(&ast, "URL"));
    }
}

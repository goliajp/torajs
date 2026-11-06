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
//! name and a read of the hidden binding gets the class declared under
//! an internal name ([`class_name`]), which the hidden binding holds, so
//! the module's classes stay the global ones and the program's own
//! binding is left alone. Its `name` is still the global one
//! ([`reflected_name`]).

use super::super::{Ast, Expr, Stmt};
use super::url::{NAME, PARAMS};

/// The binding the `url` module reads `URL` through.
pub(crate) const HIDDEN: &str = "__URL";
/// The binding it reads `URLSearchParams` through.
pub(crate) const HIDDEN_PARAMS: &str = "__URLSearchParams";

/// The name `URL` is declared under where the program has a binding of
/// its own named `URL`.
pub(crate) const INTERNAL: &str = "__URL_global";
/// The same for `URLSearchParams`.
pub(crate) const INTERNAL_PARAMS: &str = "__URLSearchParams_global";

/// The name the injected class for the global `global` (`URL` or
/// `URLSearchParams`) is declared under: the internal one when the
/// program has a class by that name without having spelled it, else
/// the global name. Asked after the classes are desugared, which is
/// what records them.
pub(crate) fn class_name(ast: &Ast, global: &str) -> &'static str {
    let (name, internal) = if global == NAME {
        (NAME, INTERNAL)
    } else {
        (PARAMS, INTERNAL_PARAMS)
    };
    if !ast.source_dunder_idents.contains(internal) && ast.class_parents.contains_key(internal) {
        internal
    } else {
        name
    }
}

/// The `name` the class declared as `cname` reflects, when it is one
/// of the classes injected under the internal name: the global name,
/// as the class is the global one. Only the class object's `name`
/// says so; the class's layout row keeps the internal name, which is
/// what tells it from the program's own class of the global name.
#[inline]
pub(crate) fn reflected_name(ast: &Ast, cname: &str) -> Option<&'static str> {
    let global = match cname {
        INTERNAL => NAME,
        INTERNAL_PARAMS => PARAMS,
        _ => return None,
    };
    (class_name(ast, global) == cname).then_some(global)
}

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

/// The `url` module's binding of `URL` (`const __url_URL = __URL`).
const MODULE_HOLDER: &str = "__url_URL";

/// The module's binding under its own name or the one the module
/// loader renames it to (`__m<k>___url_URL`).
fn is_module_holder(name: &str) -> bool {
    let renamed = (name.strip_prefix("__m"))
        .and_then(|r| r.split_once('_'))
        .is_some_and(|(k, rest)| {
            !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()) && rest == MODULE_HOLDER
        });
    name == MODULE_HOLDER || renamed
}

/// Makes the `url` module's `new` of `URL` one of the class declared as
/// `class`: through the module's binding it would construct whatever
/// value the binding holds, which links the dynamic construction of
/// every class into the program.
pub(super) fn construct_directly(ast: &mut Ast, class: &str) {
    for e in &mut ast.exprs {
        if let Expr::New { class_name, .. } = e
            && is_module_holder(class_name)
        {
            *class_name = class.to_string();
        }
    }
}

/// The statement binding the hidden binding of the global `global` to
/// the class declared as `class`.
pub(super) fn holder(global: &str, class: &str) -> String {
    let hidden = if global == NAME {
        HIDDEN
    } else {
        HIDDEN_PARAMS
    };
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
    fn a_name_the_program_takes_leaves_the_class_an_internal_one() {
        let src = "class URL {}\nclass URLSearchParams {}\nconst A = __URL;\n\
                   const B = __URLSearchParams;\nconsole.log(A, B);\n";
        let mut ast = injected(src);
        for n in [
            "__URL",
            "__URLSearchParams",
            super::INTERNAL,
            super::INTERNAL_PARAMS,
        ] {
            assert!(toplevel_binds(&ast, n), "{n}");
        }
        assert!(!ast.source_dunder_idents.contains(super::INTERNAL));
        // the classes still reflect the global names
        crate::ast::desugar_classes(&mut ast);
        let reflected = |n| super::reflected_name(&ast, n);
        assert_eq!(reflected(super::INTERNAL), Some("URL"));
        assert_eq!(reflected(super::INTERNAL_PARAMS), Some("URLSearchParams"));
        assert_eq!(reflected("URL"), None);
    }

    #[test]
    fn no_hidden_read_injects_nothing_hidden() {
        let ast = injected("console.log(new URL(\"a:b\").href);\n");
        assert!(!toplevel_binds(&ast, "__URL"));
        let ast = injected("console.log(1);\n");
        assert!(!toplevel_binds(&ast, "URL"));
    }
}

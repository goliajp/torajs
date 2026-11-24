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
/// of the classes injected under an internal or hidden name: the
/// global name, as the class is the global one. The class object's
/// `name` says so, and so does the printed name ([`shown_range`]); the
/// layout row keeps the internal name, which is what tells it from the
/// program's own class of the global name.
#[inline]
pub(crate) fn reflected_name(ast: &Ast, cname: &str) -> Option<&'static str> {
    let global = match cname {
        INTERNAL => NAME,
        INTERNAL_PARAMS => PARAMS,
        _ => return hidden_global(ast, cname),
    };
    (class_name(ast, global) == cname).then_some(global)
}

/// The global name of an injected class declared under its hidden name.
/// Only the injected source's class counts: the injected sources' own
/// spellings are recorded as written, so the hidden name having been
/// spelled says nothing about who declared the class.
fn hidden_global(ast: &Ast, cname: &str) -> Option<&'static str> {
    if !cname.starts_with("__") || ast.injected_source_classes.is_empty() {
        return None;
    }
    let global = super::hidden_names::global_of(cname)?;
    ast.injected_source_classes
        .contains(cname)
        .then_some(global)
}

/// The part of the class name `cname` the class prints as, when it is
/// one of the classes injected under the internal name: the global
/// name inside it, so the class prints as the global one does while
/// its whole name stays apart from the program's own class. The range
/// is in bytes of `display`, the name the layout row carries.
pub(crate) fn shown_range(ast: &Ast, cname: &str, display: &str) -> Option<(u32, u32)> {
    let global = reflected_name(ast, cname)?;
    let at = display.find(global)?;
    Some((at as u32, global.len() as u32))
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

/// Makes each `new` of an alias of the hidden binding of the global
/// `global` (`import { URL as U }` lands `const U = __URL`) one of the
/// class declared as `class`, as for the module's own binding: the
/// alias holds the class and nothing else, while a `new` through a
/// value takes the construct channel, whose twin of the class's factory
/// makes instances that do not wear the class's tag. Only a `new` the
/// alias's top-level binding reaches is rewritten: one inside a scope
/// that binds the name again (a parameter, a local, a named class
/// expression's own name) is left as written.
pub(super) fn construct_aliases_directly(ast: &mut Ast, global: &str, class: &str) {
    let mut aliases: Vec<String> = Vec::new();
    collect_aliases(ast, &ast.stmts, hidden_of(global), &mut aliases);
    for alias in aliases {
        let top: Vec<&Stmt> = ast.stmts.iter().collect();
        let Some(sites) = crate::ast::free_vars_write::unbound_sites(ast, &top, &alias) else {
            continue;
        };
        for site in sites {
            if let Expr::New { class_name, .. } = &mut ast.exprs[site.0 as usize]
                && *class_name == alias
            {
                *class_name = class.to_string();
            }
        }
    }
}

fn collect_aliases(ast: &Ast, stmts: &[Stmt], hidden: &str, out: &mut Vec<String>) {
    for s in stmts {
        match s {
            Stmt::Multi(inner) => collect_aliases(ast, inner, hidden, out),
            Stmt::LetDecl {
                name,
                init,
                mutable: false,
                is_var: false,
                ..
            } if matches!(ast.get_expr(*init), Expr::Ident(h) if h == hidden) => {
                out.push(name.clone());
            }
            _ => {}
        }
    }
}

/// The statement binding the hidden binding of the global `global` to
/// the class declared as `class`.
pub(super) fn holder(global: &str, class: &str) -> String {
    format!("const {} = {class};\n", hidden_of(global))
}

/// The hidden binding of the global `global`.
fn hidden_of(global: &str) -> &'static str {
    if global == NAME {
        HIDDEN
    } else {
        HIDDEN_PARAMS
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::toplevel_binds;
    use crate::{lexer, parser};

    fn injected(src: &str) -> crate::ast::Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast = parser::parse(src, &tokens).expect("parses");
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        crate::ast::injected_globals::inject_web_globals(&mut ast, types);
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
    fn a_hidden_injected_class_reflects_the_global_name() {
        let src = "class Blob {\n  mine = 1;\n}\nconsole.log(new File([\"a\"], \"f\").name);\n";
        let ast = injected(src);
        assert!(toplevel_binds(&ast, "__Blob"));
        assert_eq!(super::reflected_name(&ast, "__Blob"), Some("Blob"));
        assert_eq!(super::reflected_name(&ast, "Blob"), None);
        // a program's own class of the hidden name keeps its name
        let ast = injected("class __Blob {}\nconsole.log(new __Blob());\n");
        assert_eq!(super::reflected_name(&ast, "__Blob"), None);
    }

    #[test]
    fn a_new_of_an_alias_names_the_class() {
        let news = |ast: &crate::ast::Ast| -> Vec<String> {
            (ast.exprs.iter())
                .filter_map(|e| match e {
                    crate::ast::Expr::New { class_name, .. } => Some(class_name.clone()),
                    _ => None,
                })
                .collect()
        };
        let src = "const P = __URLSearchParams;\nconst U = __URL;\n\
                   console.log(new P(\"a=1\"), new U(\"a:b\"));\n";
        let ast = injected(src);
        let made = news(&ast);
        assert!(!made.iter().any(|n| n == "P" || n == "U"), "{made:?}");
        // a name bound again may be the other binding at the `new`
        let src = "const P = __URLSearchParams;\nfunction f(P: any) {\n  return new P();\n}\n\
                   console.log(f(P));\n";
        assert!(news(&injected(src)).iter().any(|n| n == "P"));
        // so may a named class expression's own name inside its body,
        // while a `new` outside it still names the class
        let src = "const P = __URLSearchParams;\nconst C = class P {\n  \
                   static m() {\n    return new P();\n  }\n};\n\
                   console.log(C.m() instanceof C, new P(\"a=1\"));\n";
        let made = news(&injected(src));
        assert_eq!(made.iter().filter(|n| *n == "P").count(), 1, "{made:?}");
        assert!(made.iter().any(|n| n == super::PARAMS), "{made:?}");
    }

    #[test]
    fn no_hidden_read_injects_nothing_hidden() {
        let ast = injected("console.log(new URL(\"a:b\").href);\n");
        assert!(!toplevel_binds(&ast, "__URL"));
        let ast = injected("console.log(1);\n");
        assert!(!toplevel_binds(&ast, "URL"));
    }
}

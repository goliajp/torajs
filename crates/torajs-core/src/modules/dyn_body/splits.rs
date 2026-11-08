//! Whether a module below an `import()` target can wait for it with
//! nothing observable moving ([`splits`]).
//!
//! The deviation left with the program-wide switch on
//! ([`super::DynBodies::enabled`]; a class, `using` or bare `let`, or
//! a `var` name declared twice keeps it off): each memo of a cycle keeps its own error, where
//! §16.2.1.6.1.3 gives the whole strongly connected component one
//! `[[EvaluationError]]`.

use crate::ast::{Ast, Expr, Stmt};

/// Whether a module only an `import()` reaches splits: its function
/// declarations land at the top level and initialize at program start,
/// every other statement waits in its evaluation function. That moves
/// nothing observable only when the functions are all that initializes
/// there — §16.2.1.6.4 InitializeEnvironment instantiates them before
/// any module body runs anyway, and the waiting statements then read
/// nothing but imports and those functions. So the module splits when
/// - its top level declares no value besides functions and, on the walk
///   that collects the body (`inits_wait`), single-name `let` / `const`
///   / `var` declarations with an initializer ([`init_waits`]: the
///   initialization waits with the body) and bare single-name `var`s, a
///   `var` name declared by no other top-level declaration
///   ([`vars_once`]): no class / `using`, no `export default`
///   but of an anonymous function definition or, on the walk that
///   collects the body, of an expression (import and re-export
///   clauses, local export lists and type-level declarations bind no
///   value of its own). A named one is parsed as an expression whose
///   name binds only inside it, so a body statement calling that name
///   would throw where it never ran
/// - no other statement binds a `var` at any depth outside a function
///   (in the evaluation function it would bind there)
///
/// A top-level `await` or `for await` keeps nothing whole: the module
/// then evaluates asynchronously (`dyn_import_eval::async_eval`).
///
/// A multi-name or destructuring declaration reaches here cut into one
/// statement per piece (`split_decls`), so each of its bindings is one
/// such single-name declaration.
///
/// `inits_wait`: the walk collects the module's body, so those
/// initializations wait with it; any other walk splits only around
/// functions.
pub(in crate::modules) fn splits(ast: &Ast, lib_section: &[Stmt], inits_wait: bool) -> bool {
    splits_keeping(ast, lib_section, inits_wait, |_| false)
}

/// [`splits`], with the class declarations `class_stays` accepts
/// landing at the top level beside the functions.
pub(in crate::modules) fn splits_keeping(
    ast: &Ast,
    lib_section: &[Stmt],
    inits_wait: bool,
    class_stays: impl Fn(&Stmt) -> bool,
) -> bool {
    let waits = |d: &Stmt| inits_wait && (init_waits(ast, d) || bare_var(ast, d));
    let all = lib_section.iter().all(|s| match s {
        Stmt::ImportDecl { .. } | Stmt::AmbientDecl { .. } => true,
        Stmt::ExportDecl { inner: Some(d), .. } => {
            declares_no_value(d) || waits(d) || class_stays(d)
        }
        Stmt::ExportDecl {
            default_expr: Some(e),
            ..
        } => {
            let fn_def = ast.fn_expr_exprs.contains(e) || ast.gen_fn_exprs.contains_key(e);
            !ast.fn_expr_self_names.contains_key(e) && (fn_def || inits_wait)
        }
        Stmt::ExportDecl { .. } => true,
        Stmt::LetDecl { .. } => waits(s),
        Stmt::ClassDecl { .. } => class_stays(s),
        Stmt::UsingDecl { .. } => false,
        Stmt::Multi(_) if !crate::modules::inject_export::declares_nothing(ast, s) => false,
        other => declares_no_value(other) || !binds_var(other),
    });
    all && vars_once(lib_section)
}

/// [`splits`] for the module at `path`. A built-in module's class
/// declarations land beside its functions when defining one runs
/// nothing ([`builtin_class_stays`]): no code but the module and the
/// built-in modules importing it can name the class, and none of them
/// reads it before the module evaluates, so defining it at program
/// start moves nothing a program can observe.
pub(in crate::modules) fn splits_at(
    ast: &Ast,
    lib_section: &[Stmt],
    inits_wait: bool,
    path: &std::path::Path,
) -> bool {
    if !crate::modules::load_builtin::is_builtin(path) {
        return splits(ast, lib_section, inits_wait);
    }
    splits_keeping(ast, lib_section, inits_wait, |c| {
        builtin_class_stays(ast, lib_section, c)
    })
}

/// A class declaration whose definition (§15.7.14) runs no code: no
/// computed member name but a well-known symbol, no static field or
/// block, and a heritage that is absent or a name no top-level `let` /
/// `const` / `var` of the module binds (a class of its own, an import,
/// or a global constructor), so it holds a value before any statement
/// runs.
fn builtin_class_stays(ast: &Ast, lib_section: &[Stmt], s: &Stmt) -> bool {
    let Stmt::ClassDecl {
        decl_id,
        parent,
        static_init,
        ..
    } = s
    else {
        return false;
    };
    if !static_init.is_empty() || !computed_keys_are_symbols(ast, *decl_id) {
        return false;
    }
    let Some(p) = parent else {
        return true;
    };
    let Expr::Ident(base) = ast.get_expr(*p) else {
        return false;
    };
    !lib_section.iter().any(|t| {
        let t = match t {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            other => other,
        };
        matches!(t, Stmt::LetDecl { name, .. } if name == base)
    })
}

/// Every computed member name of the class is a well-known symbol
/// (`[Symbol.iterator]`), which the class lowering reads by name.
fn computed_keys_are_symbols(ast: &Ast, decl_id: u32) -> bool {
    (ast.class_computed_keys.iter())
        .filter(|((_, sent), _)| crate::ast::class_computed_owner::owns(ast, sent, decl_id))
        .all(|(_, key)| match ast.get_expr(*key) {
            Expr::Member { obj, .. } => {
                matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Symbol")
            }
            _ => false,
        })
}

/// A single-name `let` / `const` / `var` with an initializer: the one
/// declaration whose initialization waits.
pub(in crate::modules) fn init_waits(ast: &Ast, s: &Stmt) -> bool {
    matches!(s, Stmt::LetDecl { init, .. } if !matches!(ast.get_expr(*init), Expr::Uninit))
}

/// `var x;`: nothing to run, the hoist binds it undefined.
fn bare_var(ast: &Ast, s: &Stmt) -> bool {
    matches!(s, Stmt::LetDecl { is_var: true, init, .. } if matches!(ast.get_expr(*init), Expr::Uninit))
}

/// Every top-level `var` name is declared once at the top level: one
/// `var` declaration shares its binding with no other declaration (a
/// second `var`, a function), whose initialization would not wait.
fn vars_once(lib_section: &[Stmt]) -> bool {
    let decl = |s: &Stmt| -> Option<(String, bool)> {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            other => other,
        };
        match s {
            Stmt::LetDecl { name, is_var, .. } => Some((name.clone(), *is_var)),
            Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => Some((name.clone(), false)),
            _ => None,
        }
    };
    let decls: Vec<(String, bool)> = lib_section.iter().filter_map(decl).collect();
    decls
        .iter()
        .filter(|(_, is_var)| *is_var)
        .all(|(n, _)| decls.iter().filter(|(m, _)| m == n).count() == 1)
}

/// Where a walk sends its waiting statements: `inits` says the
/// initializations of its [`init_waits`] declarations wait there too
/// (a candidate's or a module's own walk, the switch on).
pub(in crate::modules) struct Deferred<'a> {
    pub(in crate::modules) stmts: &'a mut Vec<Stmt>,
    pub(in crate::modules) inits: bool,
}

/// A function, a type, an ambient declaration, or the empty statement
/// an overload signature parses to.
fn declares_no_value(s: &Stmt) -> bool {
    match s {
        Stmt::FnDecl { .. } | Stmt::TypeDecl { .. } | Stmt::AmbientDecl { .. } => true,
        Stmt::Block(b) => b.is_empty(),
        _ => false,
    }
}

/// A `var` anywhere in the statement, outside a nested function.
fn binds_var(s: &Stmt) -> bool {
    matches!(s, Stmt::LetDecl { is_var: true, .. })
        || crate::ast::desugar_with::walk::stmt_children_ref(s)
            .into_iter()
            .any(binds_var)
}

#[cfg(test)]
mod tests {
    fn splits(src: &str) -> bool {
        split_as(src, true)
    }

    fn split_as(src: &str, inits_wait: bool) -> bool {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let stmts = std::mem::take(&mut ast.stmts);
        let section = crate::modules::split_decls::split_declarations(&ast, stmts);
        super::splits(&ast, &section, inits_wait)
    }

    #[test]
    fn functions_imports_and_statements_split() {
        let src = "import { a } from \"./a.ts\";\n\
                   export * from \"./b.ts\";\n\
                   export { c } from \"./c.ts\";\n\
                   function f() { var q = 1; return q; }\n\
                   export function g() { return f(); }\n\
                   export default function () { return 2; }\n\
                   console.log(a, g());\n\
                   if (a) { let y = 1; console.log(y); }\n";
        assert!(splits(src));
    }

    #[test]
    fn an_overload_signature_splits() {
        let src = "export function f(a: string): string;\n\
                   export function f(a: number): number;\n\
                   export function f(a: any): any { return a; }\n\
                   console.log(f(1));\n";
        assert!(splits(src));
    }

    /// [`super::splits_at`] of `src` as the built-in module `node:x`.
    fn builtin_splits(src: &str) -> bool {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let stmts = std::mem::take(&mut ast.stmts);
        let section = crate::modules::split_decls::split_declarations(&ast, stmts);
        super::splits_at(&ast, &section, true, std::path::Path::new("node:events"))
    }

    #[test]
    fn a_built_in_module_keeps_a_class_whose_definition_runs_nothing() {
        for src in [
            "class A {}\nexport class B extends A { m() { return 1; } }\n",
            "import { E } from \"node:x\";\nclass C extends E {}\n",
            "class D extends Error { static get k() { return 1; } }\n",
            "class I { [Symbol.iterator]() { return [][Symbol.iterator](); } }\n",
        ] {
            assert!(builtin_splits(src), "{src}");
            assert!(!splits(src), "{src}");
        }
        for src in [
            "class S { static n = 1; }\n",
            "class B { static { console.log(1); } }\n",
            "const k = \"m\";\nclass K { [k]() {} }\n",
            "function mk() { return class {}; }\nconst Base = mk();\nclass H extends Base {}\n",
        ] {
            assert!(!builtin_splits(src), "{src}");
        }
    }

    #[test]
    fn any_other_value_declaration_keeps_the_module_whole() {
        for src in [
            "class C {}\n",
            "export class D {}\n",
            "export default function foo() { return 1; }\nfoo();\n",
            "export default function* gen() {}\n",
        ] {
            assert!(!splits(src), "{src}");
        }
    }

    #[test]
    fn a_destructuring_assignment_or_comma_statement_splits() {
        for src in [
            "export var s = \"a\";\n[s] = [\"b\"];\n",
            "export let o = { n: 1 };\n({ o } = { o: { n: 2 } });\n",
            "let a = 0;\nlet b = 0;\na = [b] = [2];\na = 1, [b] = [3];\n",
            "let r: number[] = [];\n[, ...r] = [1, 2, 3];\n",
        ] {
            assert!(splits(src), "{src}");
        }
    }

    #[test]
    fn a_multi_name_or_destructuring_declaration_splits_as_its_pieces() {
        for src in [
            "const a = 1, b = a + 1;\n",
            "var a = 1, b = 2;\n",
            "const { p } = { p: 1 };\n",
            "let [x, y = 2] = [1];\n",
            "export var [v, ...w] = [1, 2];\n",
        ] {
            assert!(splits(src), "{src}");
        }
        assert!(!splits("var [r] = [1];\nvar r = 2;\n"));
    }

    #[test]
    fn a_var_below_a_statement_keeps_the_module_whole() {
        assert!(!splits("if (true) { var q = 5; }\n"));
        assert!(!splits("for (var i = 0; i < 3; i++) {}\n"));
        assert!(splits("for (let i = 0; i < 3; i++) {}\n"));
    }

    #[test]
    fn a_module_splits_around_single_name_let_const_and_var() {
        for src in [
            "const k = 1;\nconsole.log(k);\n",
            "let n = 0;\n",
            "export let v = f();\nfunction f() { return 1; }\n",
            "var r = 1;\n",
            "export var t: number = 2;\nvar u;\n",
            "export let v = 0;\n",
            "export default 1 + 2;\n",
            "export default () => 1;\n",
        ] {
            assert!(splits(src), "{src}");
            // a walk that does not collect the body splits only around functions
            assert!(!split_as(src, false), "{src}");
        }
        for src in [
            "let y;\n",
            "var r = 1;\nvar r = 2;\n",
            "function r() {}\nvar r = 1;\n",
            "export class D {}\n",
        ] {
            assert!(!splits(src), "{src}");
        }
    }

    #[test]
    fn a_top_level_await_splits() {
        for src in [
            "const w = await 1;\n",
            "await Promise.resolve();\nconsole.log(1);\n",
            "for await (const v of [1]) console.log(v);\n",
        ] {
            assert!(splits(src), "{src}");
        }
        assert!(!splits("for await (var v of [1]) console.log(v);\n"));
    }

    #[test]
    fn a_later_walk_splits_only_around_functions() {
        for src in [
            "const k = 1;\nconsole.log(k);\n",
            "let n = 0;\n",
            "var r = 1;\n",
            "var u;\n",
            "export let v = 0;\n",
        ] {
            assert!(!split_as(src, false), "{src}");
        }
        assert!(split_as("function f() {}\nconsole.log(f());\n", false));
    }
}

//! A built-in module's declarations nothing reaches are dropped before
//! the program is checked and lowered.
//!
//! The walk that evaluates a module lands every one of its
//! declarations, requested or not, and each of its own imports whole.
//! For a built-in module written in TypeScript that is the whole
//! library behind `import { strictEqual } from "node:assert"`: the
//! checks nobody called, the modules they import, and the objects a
//! default export collects them in, which keep all of it referenced.
//!
//! What may go is what evaluating does nothing observable for:
//! - a function declaration
//! - a class declaration with no heritage but a global error constructor,
//!   no static initializer and no computed key; a class an annotation names stays with the statement
//!   whose annotation it is ([`anns`])
//! - an interface or object type declaration, which an annotation names
//!   as it does a class; the optional members it declares go with it, so
//!   lowering finds no optional member of it to plan casts for
//! - a `const` whose initializer only builds a value out of literals,
//!   functions and bindings already initialized, or asks the symbol
//!   registry for a string key ([`inert`])
//! - a namespace object over such declarations, whose fields are cells
//! - a statement storing such a binding in a property of a function
//!   declaration (`ok.equal = equal`), which goes with that function
//!
//! Each stays when a statement that stays references it, or when a
//! type query names it (`let f: typeof format`): queries are resolved
//! after this sweep, against the declaration's own signature. Only the
//! declarations a built-in module landed are judged: when its body runs
//! against the program's own is the host's to say, so a store into an
//! object nothing can reach needs no accessor on a prototype ruled out,
//! and no source of one names a declaration by `eval`. A program that
//! calls `eval` directly keeps everything, as the wrapper rewrite does.

use super::{has_direct_eval, in_builtin};
use crate::ast::free_vars::top_refs_among;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

mod anns;
mod decls;

use decls::decl_name;

/// What one top-level statement is to the sweep.
enum Kind {
    /// It stays, and so does what it references.
    Root,
    /// A declaration that goes unless referenced.
    Decl,
    /// A property store that goes with the function it stores into.
    Store(String),
}

/// Drop the declarations of built-in modules, named by `builtin_decls`,
/// that no statement left references.
pub(super) fn drop_unreached(
    ast: &mut Ast,
    builtin_exprs: &[Range<usize>],
    builtin_decls: &HashSet<String>,
) {
    if builtin_decls.is_empty() || has_direct_eval(ast) {
        return;
    }
    let kinds = kinds(ast, builtin_exprs, builtin_decls);
    let names: HashSet<String> = (ast.stmts.iter().zip(&kinds))
        .filter(|(_, k)| matches!(k, Kind::Decl))
        .filter_map(|(s, _)| Some(decl_name(s)?.to_string()))
        .collect();
    if names.is_empty() {
        return;
    }
    // only a program that leaves a candidate walks its annotations
    let classes: HashSet<String> = (ast.stmts.iter().zip(&kinds))
        .filter_map(|(s, k)| match (s, k) {
            (Stmt::ClassDecl { name, .. } | Stmt::TypeDecl { name, .. }, Kind::Decl) => {
                Some(name.clone())
            }
            _ => None,
        })
        .collect();
    let anns = anns::ann_refs(ast, &classes);
    let index: HashMap<&str, usize> = (ast.stmts.iter().zip(&kinds).enumerate())
        .filter(|(_, (_, k))| matches!(k, Kind::Decl))
        .filter_map(|(i, (s, _))| Some((decl_name(s)?, i)))
        .collect();
    let rebound: Vec<String> = names.iter().cloned().collect();
    let mut stores: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut live = vec![false; ast.stmts.len()];
    let mut work: Vec<usize> = Vec::new();
    for (i, k) in kinds.iter().enumerate() {
        match k {
            Kind::Root => {
                live[i] = true;
                work.push(i);
            }
            Kind::Store(owner) => stores.entry(owner.as_str()).or_default().push(i),
            Kind::Decl => {}
        }
    }
    let mut refs: Vec<String> = (anns.global.into_iter())
        .filter(|n| names.contains(n))
        .collect();
    for e in decls::side_table_exprs(ast) {
        top_refs_among(ast, &Stmt::Expr(e), &names, &rebound, &mut refs);
    }
    loop {
        for name in refs.drain(..) {
            let at = index[name.as_str()];
            if !std::mem::replace(&mut live[at], true) {
                work.push(at);
                for &s in stores.get(name.as_str()).into_iter().flatten() {
                    live[s] = true;
                    work.push(s);
                }
            }
        }
        let Some(i) = work.pop() else { break };
        top_refs_among(ast, &ast.stmts[i], &names, &rebound, &mut refs);
        refs.extend(anns.per_stmt[i].iter().cloned());
    }
    if live.iter().all(|l| *l) {
        return;
    }
    decls::forget_dropped(ast, &live);
    let mut live = live.into_iter();
    ast.stmts.retain(|_| live.next().unwrap_or(true));
    // no later whole-arena pass may read a dropped statement back
    let floor = builtin_exprs.iter().map(|r| r.start).min().unwrap_or(0);
    crate::modules::sweep_dead_exprs(ast, floor);
}

/// Whether `parent` reads a global error constructor, which a class
/// may extend with nothing observable done.
fn error_class(ast: &Ast, parent: ExprId, global: &dyn Fn(&str) -> bool) -> bool {
    matches!(ast.get_expr(parent), Expr::Ident(n)
        if global(n) && matches!(n.as_str(), "Error" | "TypeError" | "RangeError"))
}

/// Whether the class `class` has a computed key, whose evaluation the
/// class declaration runs.
fn computed_keys(ast: &Ast, class: &str) -> bool {
    ast.class_computed_keys.keys().any(|(c, _)| c == class)
        || (ast.class_computed_static_fields.iter()).any(|(c, ..)| c == class)
}

/// Each top-level statement's [`Kind`].
fn kinds(ast: &Ast, builtin_exprs: &[Range<usize>], builtin_decls: &HashSet<String>) -> Vec<Kind> {
    let mut declared: HashMap<&str, usize> = HashMap::new();
    for n in ast.stmts.iter().filter_map(decl_name) {
        *declared.entry(n).or_default() += 1;
    }
    let once = |n: &str| declared.get(n) == Some(&1);
    // a name no top-level statement declares reads the global binding
    let global = |n: &str| !declared.contains_key(n);
    // a class's parser synthetics follow their class
    let own = |n: &str| {
        once(n)
            && builtin_decls.contains(n)
            && !n.starts_with("__ccmk_")
            && !n.starts_with("__cm_gen_")
    };
    let fns: HashSet<&str> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, .. } if once(name) => Some(name.as_str()),
            _ => None,
        })
        .collect();
    // the bindings initialized once the statements so far have run
    let mut ready: HashSet<&str> = HashSet::new();
    let mut out = Vec::with_capacity(ast.stmts.len());
    for s in &ast.stmts {
        // the hidden bindings of the injected classes are bound ahead
        // of every statement
        let settled = |n: &str| {
            fns.contains(n)
                || ready.contains(n)
                || (global(n) && crate::ast::injected_globals::url::is_hidden(n))
        };
        let kind = match s {
            Stmt::FnDecl { name, .. } if own(name) => Kind::Decl,
            Stmt::LetDecl {
                name,
                init,
                mutable: false,
                is_var: false,
                ..
            } if once(name)
                && (namespace_of(ast, name, *init, builtin_decls)
                    || (own(name) && inert(ast, *init, &settled, &global))) =>
            {
                Kind::Decl
            }
            Stmt::ClassDecl {
                name,
                parent,
                static_init,
                ..
            } if own(name)
                && parent.is_none_or(|p| error_class(ast, p, &global))
                && static_init.is_empty()
                && !computed_keys(ast, name) =>
            {
                Kind::Decl
            }
            Stmt::TypeDecl { name, .. } if own(name) => Kind::Decl,
            Stmt::Expr(e) if in_builtin(builtin_exprs, *e) => {
                match store(ast, *e)
                    .filter(|&(owner, v)| fns.contains(owner) && own(owner) && settled(v))
                {
                    Some((owner, _)) => Kind::Store(owner.to_string()),
                    None => Kind::Root,
                }
            }
            _ => Kind::Root,
        };
        out.push(kind);
        match s {
            Stmt::LetDecl {
                name,
                mutable: false,
                is_var: false,
                ..
            }
            | Stmt::ClassDecl { name, .. }
                if once(name) =>
            {
                ready.insert(name);
            }
            _ => {}
        }
    }
    out
}

/// Whether `name` is bound to the namespace object of a built-in
/// module: every field a cell over a declaration one landed.
fn namespace_of(ast: &Ast, name: &str, init: ExprId, builtin_decls: &HashSet<String>) -> bool {
    let Expr::ObjectLit { fields } = ast.get_expr(init) else {
        return false;
    };
    ast.namespace_bindings.contains_key(name)
        && !fields.is_empty()
        && fields
            .iter()
            .all(|(_, v)| matches!(ast.get_expr(*v), Expr::Ident(n) if builtin_decls.contains(n)))
}

/// The function and the binding of `<function>.<property> = <binding>`.
/// A store into a function's `name` / `length` (non-writable) or
/// `caller` / `arguments` (non-writable or a throwing accessor) throws
/// in module code, so it is no store this sweep may drop.
fn store(ast: &Ast, e: ExprId) -> Option<(&str, &str)> {
    let Expr::Assign { target, value } = ast.get_expr(e) else {
        return None;
    };
    let Expr::Member { obj, name } = ast.get_expr(*target) else {
        return None;
    };
    if matches!(name.as_str(), "name" | "length" | "caller" | "arguments") {
        return None;
    }
    match (ast.get_expr(*obj), ast.get_expr(*value)) {
        (Expr::Ident(owner), Expr::Ident(v)) => Some((owner, v)),
        _ => None,
    }
}

/// Whether evaluating `e` only builds a value: it runs no code, reads
/// no property and no binding but a `settled` one (or the `global`
/// `Symbol.for`), so it cannot throw and nothing can tell whether it
/// ran.
fn inert(
    ast: &Ast,
    e: ExprId,
    settled: &dyn Fn(&str) -> bool,
    global: &dyn Fn(&str) -> bool,
) -> bool {
    match ast.get_expr(e) {
        Expr::String(_)
        | Expr::Number(_)
        | Expr::BigInt { .. }
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Regex { .. }
        | Expr::ArrowFn { .. } => true,
        Expr::Ident(n) => settled(n),
        // `Symbol.for("key")`: the registry mints a key's symbol on
        // first ask, and a later `Symbol.for` / `Symbol.keyFor` answers
        // the same whether or not this call ran
        Expr::Call { callee, args } => {
            matches!(ast.get_expr(*callee), Expr::Member { obj, name }
                if name == "for" && matches!(ast.get_expr(*obj), Expr::Ident(s) if s == "Symbol" && global(s)))
                && matches!(args.as_slice(), [a] if matches!(ast.get_expr(*a), Expr::String(_)))
        }
        Expr::Array(items) => items.iter().all(|i| inert(ast, *i, settled, global)),
        // a parser-synthesized key is a spread, an accessor or a
        // computed key
        Expr::ObjectLit { fields } => fields.iter().all(|(k, v)| {
            k.as_str().is_some_and(|k| !k.starts_with("__")) && inert(ast, *v, settled, global)
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::Stmt;

    /// The names of the top-level functions and `const`s left once the
    /// program `src`, beside a module `./lib` holding `lib`, links.
    fn linked(tag: &str, lib: &str, src: &str) -> Vec<String> {
        (linked_ast(tag, lib, src).stmts.iter())
            .filter_map(|s| match s {
                Stmt::FnDecl { name, .. } | Stmt::LetDecl { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    fn linked_ast(tag: &str, lib: &str, src: &str) -> crate::ast::Ast {
        let dir = std::env::temp_dir().join(format!("torajs-unread-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lib.ts"), lib).unwrap();
        let entry = dir.join("main.ts");
        std::fs::write(&entry, src).unwrap();
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let conditions = crate::modules::DEFAULT_CONDITIONS;
        let out = crate::modules::resolve_imports(&mut ast, &dir, Some(&entry), conditions);
        std::fs::remove_dir_all(&dir).unwrap();
        out.expect("resolve");
        ast
    }

    /// Whether `name` is left, under its own spelling or the one a
    /// declaration nobody requested lands under (`__m<k>_<name>`).
    fn has(names: &[String], name: &str) -> bool {
        names.iter().any(|n| {
            let own = n.strip_prefix("__m").and_then(|rest| {
                let (k, own) = rest.split_once('_')?;
                k.bytes().all(|b| b.is_ascii_digit()).then_some(own)
            });
            n == name || own == Some(name)
        })
    }

    #[test]
    fn one_check_lands_without_the_ones_nobody_named() {
        let src = "import { strictEqual } from \"node:assert\";\nstrictEqual(1, 1);\n";
        let kept = linked("one", "", src);
        assert!(has(&kept, "strictEqual"), "{kept:?}");
        for gone in ["ok", "strict", "throws", "rejects", "match", "deepEqual"] {
            assert!(!has(&kept, gone), "{gone}: {kept:?}");
        }
        // nor the module only they import from
        assert!(!has(&kept, "__deep"), "{kept:?}");
    }

    #[test]
    fn a_store_stays_with_the_function_it_stores_into() {
        let src = "import { strict } from \"node:assert\";\nconsole.log(strict);\n";
        let kept = linked("store", "", src);
        // `strict.ok = ok` keeps `ok`, and with it what is stored there
        for name in [
            "strict",
            "throws",
            "deepStrictEqual",
            "ok",
            "deepEqual",
            "__deep",
        ] {
            assert!(has(&kept, name), "{name}: {kept:?}");
        }
    }

    #[test]
    fn an_unread_object_keeps_nothing() {
        let src = "import { format } from \"node:util\";\nconsole.log(format(\"%d\", 1));\n";
        let kept = linked("format", "", src);
        assert!(has(&kept, "format"), "{kept:?}");
        for gone in ["__util", "parseArgs", "callbackify", "types", "isDate"] {
            assert!(!has(&kept, gone), "{gone}: {kept:?}");
        }
        let src = "import util from \"node:util\";\nconsole.log(util);\n";
        let kept = linked("object", "", src);
        for name in ["parseArgs", "callbackify", "isDate"] {
            assert!(has(&kept, name), "{name}: {kept:?}");
        }
    }

    #[test]
    fn a_registry_symbol_goes_unless_read() {
        let src = "import { format } from \"node:util\";\nconsole.log(format(\"%d\", 1));\n";
        let kept = linked("symfor", "", src);
        assert!(!has(&kept, "__promisify_custom"), "{kept:?}");
        // read by what inspects a value
        assert!(has(&kept, "custom"), "{kept:?}");
        // the program's own `Symbol` is no registry
        let src = "import { format } from \"node:util\";\n\
                   const Symbol: any = { for: (k: string) => k };\n\
                   console.log(format(\"%d\", 1), Symbol);\n";
        let kept = linked("symfor-own", "", src);
        assert!(has(&kept, "__promisify_custom"), "{kept:?}");
    }

    #[test]
    fn one_check_lands_without_inspect() {
        let src = "import { isDate } from \"node:util/types\";\nconsole.log(isDate(1));\n";
        let kept = linked("types-one", "", src);
        assert!(has(&kept, "isDate"), "{kept:?}");
        for gone in ["__look_up", "functionKind", "custom", "inspect"] {
            assert!(!has(&kept, gone), "{gone}: {kept:?}");
        }
    }

    #[test]
    fn a_type_query_keeps_what_it_names() {
        let src = "import { format } from \"node:util\";\n\
                   import { strictEqual } from \"node:assert\";\n\
                   let f: typeof format | null = null;\n\
                   const g = (x: typeof strictEqual) => 1;\nconsole.log(f, g);\n";
        let kept = linked("query", "", src);
        for name in ["format", "strictEqual"] {
            assert!(has(&kept, name), "{name}: {kept:?}");
        }
        assert!(!has(&kept, "deepEqual"), "{kept:?}");
    }

    #[test]
    fn a_direct_eval_keeps_every_declaration() {
        let src = "import { strictEqual } from \"node:assert\";\neval(\"strictEqual\");\n";
        let kept = linked("eval", "", src);
        for name in ["throws", "deepEqual", "ok"] {
            assert!(has(&kept, name), "{name}: {kept:?}");
        }
    }

    #[test]
    fn the_program_s_own_declarations_stay() {
        let lib = "export function used() { return 1; }\n\
                   export function unused() { return 2; }\nconst table = { used };\n";
        let src = "import { used } from \"./lib\";\nimport { format } from \"node:util\";\n\
                   function idle() {}\nconsole.log(format(\"%d\", used()));\n";
        let kept = linked("own", lib, src);
        for name in ["used", "unused", "table", "idle"] {
            assert!(has(&kept, name), "{name}: {kept:?}");
        }
    }

    #[test]
    fn an_interface_nobody_names_goes_with_its_optional_members() {
        let unread = "import { AssertionError } from \"node:assert\";\nconsole.log(1);\n";
        let read = "import { AssertionError } from \"node:assert\";\n\
                    console.log(new AssertionError({ message: \"m\" }).message);\n";
        for (tag, src, kept) in [("iface0", unread, false), ("iface1", read, true)] {
            let ast = linked_ast(tag, "", src);
            let declared = (ast.stmts.iter()).any(
                |s| matches!(s, Stmt::TypeDecl { name, .. } if name.ends_with("AssertionErrorOptions")),
            );
            assert_eq!(declared, kept, "{src}");
            assert_eq!(ast.optional_members.none(), !kept, "{src}");
        }
    }
}

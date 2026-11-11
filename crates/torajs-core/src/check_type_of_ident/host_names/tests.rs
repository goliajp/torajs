use torajs_target::{Profile, TargetSpec};

use super::{available, profile, unavailable_error};
use crate::ast::{Ast, Expr, ExprId};
use crate::{lexer, parser};

const FREESTANDING: &str = "wasm32-unknown-unknown";

fn target(triple: &str) -> Option<&'static TargetSpec> {
    Some(TargetSpec::lookup(triple).expect("a triple of the table"))
}

fn desugared(src: &str, triple: &str) -> Ast {
    let tokens = lexer::tokenize(src).expect("lexes");
    let mut ast = parser::parse(src, &tokens).expect("parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    ast.host_target = target(triple);
    crate::ast::desugar_globalthis_members(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    ast
}

fn check(src: &str, triple: &str) -> Result<(), String> {
    crate::check::check_with_arity(&desugared(src, triple)).map(|_| ())
}

/// An Ast for `triple` with no source to place a read in.
fn bare(triple: &str) -> Ast {
    Ast {
        host_target: target(triple),
        ..Ast::default()
    }
}

const SOURCES: [&str; 4] = [
    "process.exit(0);\n",
    "let t = typeof process;\nconsole.log(t);\n",
    "let p = globalThis.process;\nconsole.log(p);\n",
    "fetch(\"x\");\n",
];

#[test]
fn the_default_profile_is_native() {
    assert_eq!(profile(&Ast::default()), Profile::Native);
}

/// The globals missing on some profile.
const HOST_NAMES: [&str; 15] = [
    "process",
    "Bun",
    "fs",
    "fs_promises",
    "fetch",
    "crypto",
    "os",
    "child_process",
    "http",
    "setTimeout",
    "setInterval",
    "clearTimeout",
    "clearInterval",
    "setImmediate",
    "clearImmediate",
];

#[test]
fn only_the_host_names_miss_a_profile() {
    for name in crate::globals_table::names() {
        let everywhere = [Profile::Native, Profile::Wasi, Profile::Freestanding]
            .into_iter()
            .all(|p| available(name, p));
        assert_eq!(everywhere, !HOST_NAMES.contains(&name), "{name}");
    }
}

#[test]
fn every_host_name_exists_on_native_and_wasi() {
    for name in HOST_NAMES {
        assert!(available(name, Profile::Native), "{name}");
        assert!(available(name, Profile::Wasi), "{name}");
        assert!(!available(name, Profile::Freestanding), "{name}");
    }
}

#[test]
fn other_names_exist_everywhere() {
    for name in ["console", "Math", "performance", "globalThis", "x"] {
        assert!(available(name, Profile::Freestanding), "{name}");
        assert_eq!(
            unavailable_error(name, &bare(FREESTANDING), ExprId(0)),
            None
        );
    }
}

#[test]
fn a_native_wasi_or_unnamed_target_has_every_host_name() {
    for t in [
        None,
        target("aarch64-apple-darwin"),
        target("wasm32-wasip2"),
    ] {
        let ast = Ast {
            host_target: t,
            ..Ast::default()
        };
        assert_eq!(unavailable_error("process", &ast, ExprId(0)), None);
    }
}

#[test]
fn a_reserved_namespace_spelling_counts_as_the_program_name() {
    let e = unavailable_error("__torajs_fs", &bare(FREESTANDING), ExprId(0)).unwrap();
    assert!(e.starts_with("error[host]: `fs` is not available"), "{e}");
}

#[test]
fn the_error_names_the_target_and_lists_the_triples_by_profile() {
    let e = unavailable_error("process", &bare(FREESTANDING), ExprId(0)).unwrap();
    let lines: Vec<&str> = e.lines().collect();
    assert_eq!(
        lines[0],
        "error[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)"
    );
    assert!(
        lines[1].starts_with("  available on: aarch64-apple-darwin, aarch64-unknown-linux-musl,"),
        "{e}"
    );
    assert!(lines[1].ends_with(" (native); wasm32-wasip2 (wasi)"), "{e}");
    assert!(!lines[1].contains(FREESTANDING), "{e}");
    assert_eq!(
        lines[2..],
        [
            "  hint: split by target with package.json \"imports\":",
            "        { \"#env\": { \"node\": \"./env.native.ts\", \"default\": \"./env.portable.ts\" } }",
        ]
    );
}

#[test]
fn native_accepts_every_source() {
    for src in SOURCES {
        check(src, "aarch64-apple-darwin").unwrap_or_else(|e| panic!("{src}: {e}"));
    }
}

#[test]
fn freestanding_rejects_a_bare_process_read() {
    let e = check(SOURCES[0], FREESTANDING).unwrap_err();
    assert!(
        e.starts_with(
            "error[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)\n  --> 1:1\n  available on: "
        ),
        "{e}"
    );
}

#[test]
fn the_location_is_the_read_s_line_and_column() {
    let src = "let a = 1;\nconsole.log(a);\nlet e =   process.env;\nconsole.log(e);\n";
    let e = check(src, FREESTANDING).unwrap_err();
    assert!(e.contains("\n  --> 3:11\n"), "{e}");
}

#[test]
fn freestanding_allows_typeof_process() {
    check(SOURCES[1], FREESTANDING).unwrap();
}

#[test]
fn freestanding_keeps_global_this_process_on_the_object() {
    check(SOURCES[2], FREESTANDING).unwrap();
    let ast = desugared(SOURCES[2], FREESTANDING);
    let member = ast
        .exprs
        .iter()
        .any(|e| matches!(e, Expr::Member { name, .. } if name == "process"));
    assert!(
        member,
        "`globalThis.process` was rewritten to the bare name"
    );
}

#[test]
fn freestanding_rejects_a_fetch_call() {
    let e = check(SOURCES[3], FREESTANDING).unwrap_err();
    assert!(
        e.starts_with(
            "error[host]: `fetch` is not available on target wasm32-unknown-unknown (profile freestanding)\n  --> 1:1\n  available on: "
        ),
        "{e}"
    );
}

#[test]
fn a_read_that_heads_no_member_or_call_leaves_the_place_out() {
    let e = check("let p = process;\nconsole.log(p);\n", FREESTANDING).unwrap_err();
    assert!(!e.contains("  --> "), "{e}");
    assert!(e.contains("\n  available on: "), "{e}");
}

/// [`desugared`] with the whole arena recorded as JavaScript source, as
/// the module resolver records a `.js` entry.
fn desugared_js(src: &str, triple: &str) -> Ast {
    let tokens = lexer::tokenize(src).expect("lexes");
    let mut ast = parser::parse(src, &tokens).expect("parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    ast.host_target = target(triple);
    ast.declared_faces.javascript_source(0..ast.exprs.len());
    crate::ast::desugar_globalthis_members(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    ast
}

/// The warnings of a JavaScript program that checks, and the names its
/// checked AST reads as unresolvable references.
fn check_js(src: &str, triple: &str) -> (Vec<String>, Vec<String>) {
    let (artifacts, warnings) = crate::check::check_with_arity_warn(&desugared_js(src, triple))
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let mut marked: Vec<String> = (artifacts.5.mono_ast.undeclared_reads.values())
        .cloned()
        .collect();
    marked.sort();
    (warnings, marked)
}

#[test]
fn javascript_reads_a_missing_host_global_as_unresolvable() {
    let (warnings, marked) = check_js(SOURCES[0], FREESTANDING);
    assert_eq!(marked, ["process"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with(
            "warning[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)\n  --> 1:1\n  available on: "
        ),
        "{warnings:?}"
    );
}

#[test]
fn javascript_calls_a_missing_fetch_through_the_unresolvable_callee() {
    let (warnings, marked) = check_js(SOURCES[3], FREESTANDING);
    assert_eq!(marked, ["fetch"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("warning[host]: `fetch` "),
        "{warnings:?}"
    );
}

#[test]
fn javascript_on_native_reads_every_host_global() {
    for src in SOURCES {
        let none: (Vec<String>, Vec<String>) = (vec![], vec![]);
        assert_eq!(check_js(src, "aarch64-apple-darwin"), none, "{src}");
    }
}

#[test]
fn javascript_typeof_and_global_this_reads_stay_quiet() {
    for src in [SOURCES[1], SOURCES[2]] {
        let none: (Vec<String>, Vec<String>) = (vec![], vec![]);
        assert_eq!(check_js(src, FREESTANDING), none, "{src}");
    }
}

#[test]
fn typescript_still_refuses_with_javascript_elsewhere_in_the_arena() {
    let mut ast = desugared(SOURCES[0], FREESTANDING);
    let end = ast.exprs.len();
    ast.declared_faces.javascript_source(end..end + 8);
    let e = check_ast(&ast).unwrap_err();
    assert!(e.starts_with("error[host]: `process` "), "{e}");
}

fn check_ast(ast: &Ast) -> Result<(), String> {
    crate::check::check_with_arity(ast).map(|_| ())
}

use torajs_target::Profile;

use super::{HOST_NAMES, available, unavailable_error};
use crate::ast::{Ast, Expr};
use crate::{lexer, parser};

fn desugared(src: &str, profile: Profile) -> Ast {
    let tokens = lexer::tokenize(src).expect("lexes");
    let mut ast = parser::parse(src, &tokens).expect("parses");
    ast.host_profile = profile;
    crate::ast::desugar_globalthis_members(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    ast
}

fn check(src: &str, profile: Profile) -> Result<(), String> {
    crate::check::check_with_arity(&desugared(src, profile)).map(|_| ())
}

const SOURCES: [&str; 4] = [
    "process.exit(0);\n",
    "let t = typeof process;\nconsole.log(t);\n",
    "let p = globalThis.process;\nconsole.log(p);\n",
    "fetch(\"x\");\n",
];

#[test]
fn the_default_profile_is_native() {
    assert_eq!(Ast::default().host_profile, Profile::Native);
}

#[test]
fn every_host_name_exists_on_native_and_wasi() {
    for (name, _) in HOST_NAMES {
        assert!(available(name, Profile::Native), "{name}");
        assert!(available(name, Profile::Wasi), "{name}");
        assert!(!available(name, Profile::Freestanding), "{name}");
    }
}

#[test]
fn other_names_exist_everywhere() {
    for name in ["console", "Math", "performance", "globalThis", "x"] {
        assert!(available(name, Profile::Freestanding), "{name}");
        assert_eq!(unavailable_error(name, Profile::Freestanding), None);
    }
}

#[test]
fn a_reserved_namespace_spelling_counts_as_the_program_name() {
    let e = unavailable_error("__torajs_fs", Profile::Freestanding).unwrap();
    assert!(e.starts_with("`fs` is not available"), "{e}");
}

#[test]
fn the_error_lists_the_triples_by_profile() {
    let e = unavailable_error("process", Profile::Freestanding).unwrap();
    assert!(
        e.starts_with("`process` is not available on target profile freestanding; available on: aarch64-apple-darwin, aarch64-unknown-linux-musl,"),
        "{e}"
    );
    assert!(e.ends_with(" (native); wasm32-wasip2 (wasi)"), "{e}");
    assert!(!e.contains("wasm32-unknown-unknown"), "{e}");
}

#[test]
fn native_accepts_every_source() {
    for src in SOURCES {
        check(src, Profile::Native).unwrap_or_else(|e| panic!("{src}: {e}"));
    }
}

#[test]
fn freestanding_rejects_a_bare_process_read() {
    let e = check(SOURCES[0], Profile::Freestanding).unwrap_err();
    assert!(
        e.contains("`process` is not available on target profile freestanding"),
        "{e}"
    );
}

#[test]
fn freestanding_allows_typeof_process() {
    check(SOURCES[1], Profile::Freestanding).unwrap();
}

#[test]
fn freestanding_keeps_global_this_process_on_the_object() {
    check(SOURCES[2], Profile::Freestanding).unwrap();
    let ast = desugared(SOURCES[2], Profile::Freestanding);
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
    let e = check(SOURCES[3], Profile::Freestanding).unwrap_err();
    assert!(
        e.contains("`fetch` is not available on target profile freestanding"),
        "{e}"
    );
}

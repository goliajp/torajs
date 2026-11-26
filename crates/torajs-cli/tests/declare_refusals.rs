//! Ambient declarations TypeScript refuses: `tr run`, `tr build` and
//! `tr check` each end with status 1 and say why on one line.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str, src: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("tr-declare-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    (dir, file)
}

/// Each of `tr run`, `tr build` and `tr check` over `src` ends with
/// status 1 and a first stderr line holding `has`.
fn refused(tag: &str, src: &str, has: &str) {
    let (dir, file) = scratch(tag, src);
    let bin = dir.join("out");
    let runs: [Vec<&str>; 3] = [
        vec!["run", file.to_str().unwrap()],
        vec!["build", file.to_str().unwrap(), "-o", bin.to_str().unwrap()],
        vec!["check", file.to_str().unwrap()],
    ];
    for args in runs {
        let out = Command::new(env!("CARGO_BIN_EXE_tr"))
            .args(&args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        let first = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        assert_eq!(out.status.code(), Some(1), "{tag} {args:?}: {stderr}");
        assert!(first.contains(has), "{tag} {args:?}: {stderr}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_initializer_on_an_ambient_let_or_var_is_a_type_error() {
    refused("let-call", "declare let v = Math.random();\n", "TS1039");
    refused("let-lit", "declare let v = 1;\n", "TS1039");
    refused("var-lit", "declare var v = \"s\";\n", "TS1039");
}

#[test]
fn an_initializer_on_a_typed_ambient_const_is_a_type_error() {
    refused("const-typed", "declare const k: number = 1;\n", "TS1039");
}

#[test]
fn a_non_literal_ambient_const_initializer_is_a_type_error() {
    refused("const-call", "declare const v = Math.random();\n", "TS1254");
    refused("const-sum", "declare const v = 1 + 2;\n", "TS1254");
}

#[test]
fn an_ambient_function_with_a_body_is_a_type_error() {
    refused(
        "fn-body",
        "declare function f(): number {\n  return 1;\n}\n",
        "TS1183",
    );
    refused("fn-body-nl", "declare function f(): void\n{\n}\n", "TS1183");
}

#[test]
fn an_ambient_generator_or_async_function_is_a_type_error() {
    refused(
        "gen",
        "declare function* g(): Generator<number>;\n",
        "TS1221",
    );
    refused(
        "async",
        "declare async function f(): Promise<void>;\n",
        "TS1040",
    );
}

#[test]
fn declare_inside_a_statement_body_is_a_type_error() {
    refused(
        "in-fn",
        "function f() {\n  declare const x: number;\n}\nf();\n",
        "TS1184",
    );
    refused("in-block", "{\n  declare let b: string;\n}\n", "TS1184");
}

#[test]
fn an_ambient_destructuring_declaration_is_refused() {
    refused(
        "destr",
        "declare const { a, b }: { a: number; b: string };\n",
        "destructuring",
    );
}

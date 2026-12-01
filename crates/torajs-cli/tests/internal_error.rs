//! How tr reports a failure of its own: a panic is an internal error
//! (first stderr line `internal error: <message> [<file>:<line>]`,
//! exit 70), a named feature tr does not implement yet is
//! `not yet supported: <feature>` (exit 3). Warnings the check reported
//! come before either.

use std::process::{Command, Output};

fn tr(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(args)
        .output()
        .unwrap()
}

fn first_line(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .to_string()
}

#[test]
fn a_panic_is_an_internal_error_with_its_location() {
    let out = tr(&["debug", "internal-error"]);
    let first = first_line(&out);
    assert_eq!(out.status.code(), Some(70), "{first}");
    assert!(
        first.starts_with("internal error: tr debug internal-error: deliberate panic [")
            && first.contains("cmd_debug.rs:")
            && first.ends_with(']'),
        "{first}"
    );
}

/// `tr run` and `tr build` over `src` both end with exit 3 and the
/// first stderr line `not yet supported: <feature>`.
fn not_supported_yet(tag: &str, src: &str, feature: &str) {
    let dir = std::env::temp_dir().join(format!("tr-nys-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    let bin = dir.join("out");
    let runs: [Vec<&str>; 2] = [
        vec!["run", file.to_str().unwrap()],
        vec!["build", file.to_str().unwrap(), "-o", bin.to_str().unwrap()],
    ];
    for args in runs {
        let out = tr(&args);
        let first = first_line(&out);
        assert_eq!(out.status.code(), Some(3), "{tag} {args:?}: {first}");
        assert_eq!(
            first,
            format!("not yet supported: {feature}"),
            "{tag} {args:?}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn object_group_by_over_a_string_is_not_supported_yet() {
    let src = "console.log(Object.groupBy(\"abc\", (c) => c));\n";
    not_supported_yet("ogb", src, "Object.groupBy over a non-array iterable");
}

#[test]
fn map_group_by_over_a_string_is_not_supported_yet() {
    let src = "console.log(Map.groupBy(\"abc\", (c) => c));\n";
    not_supported_yet("mgb", src, "Map.groupBy over a non-array iterable");
}

#[test]
fn the_proxy_constructor_read_as_a_value_is_not_supported_yet() {
    let src = "console.log(typeof Proxy.revocable);\n";
    not_supported_yet("proxy", src, "the Proxy constructor read as a value");
}

/// The non-empty stderr lines of `tr run` and `tr build` over `src`,
/// each run checked for exit `code`.
fn stderr_lines(tag: &str, src: &str, code: i32) -> [Vec<String>; 2] {
    let dir = std::env::temp_dir().join(format!("tr-err-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    let bin = dir.join("out");
    let runs: [Vec<&str>; 2] = [
        vec!["run", file.to_str().unwrap()],
        vec!["build", file.to_str().unwrap(), "-o", bin.to_str().unwrap()],
    ];
    let lines = runs.map(|args| {
        let out = tr(&args);
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(code), "{tag} {args:?}: {err}");
        (err.lines())
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
            .collect()
    });
    std::fs::remove_dir_all(&dir).unwrap();
    lines
}

/// A warning the check reports stays printed when the lowering then
/// refuses the program.
#[test]
fn a_warning_is_printed_before_a_lowering_refusal() {
    let src = "function f(): void { const x = 1; x = 2; }\n\
               console.log(typeof Proxy.revocable);\n";
    let want = [
        "warning: assignment to const `x` throws at run time",
        "not yet supported: the Proxy constructor read as a value",
    ];
    for lines in stderr_lines("warn-nys", src, 3) {
        assert_eq!(lines, want);
    }
}

/// A program that compiles again for the shells its lowering asks for
/// prints each warning once.
#[test]
fn a_recompiled_program_prints_its_warning_once() {
    let lookup = include_str!("../../../conformance/cases/fn-value-dynamic-null-001.ts");
    let src = format!("function f(): void {{ const x = 1; x = 2; }}\n{lookup}");
    let want = ["warning: assignment to const `x` throws at run time"];
    for lines in stderr_lines("warn-once", &src, 0) {
        assert_eq!(lines, want);
    }
}

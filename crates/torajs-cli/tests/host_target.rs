//! `tr check --target` / `tr build --target` on a program that reads a
//! host global only some targets have.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ENV_TS: &str = "const home = process.env.HOME;\nconsole.log(home);\n";

/// `src` written to a fresh file named `name` in a directory of its own.
fn source(name: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-host-target-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, src).unwrap();
    path
}

fn done(path: &Path) {
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

fn tr(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(args)
        .output()
        .unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn a_freestanding_check_reports_the_host_name_and_where_it_exists() {
    let path = source("env.ts", ENV_TS);
    let file = path.to_str().unwrap();
    let o = tr(&["check", "--target", "wasm32-unknown-unknown", file]);
    let e = stderr(&o);
    assert!(!o.status.success(), "{e}");
    let lines: Vec<&str> = e.lines().collect();
    let at = format!("  --> {file}:1:14");
    assert_eq!(
        lines[..2],
        [
            "error[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)",
            at.as_str(),
        ],
        "{e}"
    );
    assert!(
        lines[2].starts_with("  available on: aarch64-apple-darwin,"),
        "{e}"
    );
    assert!(lines[2].ends_with(" (native); wasm32-wasip2 (wasi)"), "{e}");
    assert!(lines[3].starts_with("  hint: "), "{e}");
    done(&path);
}

#[test]
fn a_native_check_of_the_same_program_passes() {
    let path = source("native.ts", ENV_TS);
    let o = tr(&[
        "check",
        "--target",
        "aarch64-apple-darwin",
        path.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stderr(&o), "");
    done(&path);
}

#[test]
fn another_type_error_keeps_its_form() {
    let path = source("other.ts", "let n: number = \"s\";\nconsole.log(n);\n");
    let o = tr(&[
        "check",
        "--target",
        "wasm32-unknown-unknown",
        path.to_str().unwrap(),
    ]);
    let e = stderr(&o);
    assert!(!o.status.success(), "{e}");
    assert!(e.starts_with("type error: "), "{e}");
    done(&path);
}

fn check(target: &str, path: &Path) -> Output {
    tr(&["check", "--target", target, path.to_str().unwrap()])
}

#[test]
fn a_freestanding_check_of_javascript_only_warns() {
    let path = source("env.js", ENV_TS);
    let file = path.to_str().unwrap();
    let o = check("wasm32-unknown-unknown", &path);
    let e = stderr(&o);
    assert!(o.status.success(), "{e}");
    let lines: Vec<&str> = e.lines().collect();
    let at = format!("  --> {file}:1:14");
    assert_eq!(
        lines[..2],
        [
            "warning[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)",
            at.as_str(),
        ],
        "{e}"
    );
    assert!(lines[2].starts_with("  available on: "), "{e}");
    assert!(lines[3].starts_with("  hint: "), "{e}");
    assert_eq!(lines.len(), 5, "{e}");
    done(&path);
}

#[test]
fn a_native_check_of_javascript_passes_quietly() {
    let path = source("native.js", ENV_TS);
    let o = check("aarch64-apple-darwin", &path);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stderr(&o), "");
    done(&path);
}

#[test]
fn a_freestanding_typeof_in_javascript_passes_quietly() {
    let src = "const t = typeof process;\nconsole.log(t);\n";
    let path = source("typeof.js", src);
    let o = check("wasm32-unknown-unknown", &path);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(stderr(&o), "");
    done(&path);
}

#[test]
fn javascript_reads_inside_functions_and_methods_only_warn() {
    let src = "async function a() { return process.argv; }\n\
               class C { m() { return process.pid; } }\n\
               const f = () => fetch(\"x\");\n\
               console.log(a, C, f);\n";
    let path = source("nested.js", src);
    let o = check("wasm32-unknown-unknown", &path);
    let e = stderr(&o);
    assert!(o.status.success(), "{e}");
    assert!(e.starts_with("warning[host]: "), "{e}");
    assert!(!e.contains("error"), "{e}");
    done(&path);
}

/// A desugar copies a body under fresh ids (a class's generic twin of a
/// method or constructor reading `this`, a generator's all-`any`
/// twin); the copy reads in its source's dialect.
#[test]
fn javascript_reads_in_desugared_copies_only_warn() {
    let src = "class C {\n\
               \x20 constructor() { this.a = process.pid; }\n\
               \x20 m() { return this.a + process.pid; }\n\
               }\n\
               function* gen(s) { yield s.length + process.pid; }\n\
               const g = gen;\n\
               const f = () => process.pid;\n\
               console.log(new C().m(), [...g(\"ab\")], [...gen(JSON.parse(\"[1]\"))], f);\n";
    let path = source("copies.js", src);
    let o = check("wasm32-unknown-unknown", &path);
    let e = stderr(&o);
    assert!(o.status.success(), "{e}");
    assert!(e.starts_with("warning[host]: `process` "), "{e}");
    assert!(!e.contains("error"), "{e}");
    done(&path);
}

#[test]
fn the_dialect_is_the_reading_module_s() {
    let dir = source(
        "main.ts",
        "import { home } from \"./lib.js\";\nconsole.log(home);\n",
    );
    let lib = dir.with_file_name("lib.js");
    std::fs::write(&lib, "export const home = process.env.HOME;\n").unwrap();
    let o = check("wasm32-unknown-unknown", &dir);
    let e = stderr(&o);
    assert!(o.status.success(), "{e}");
    assert!(e.starts_with("warning[host]: `process` "), "{e}");
    let entry = dir.with_file_name("main.js");
    std::fs::write(
        &entry,
        "import { home } from \"./lib2.ts\";\nconsole.log(home);\n",
    )
    .unwrap();
    let lib2 = dir.with_file_name("lib2.ts");
    std::fs::write(&lib2, "export const home = process.env.HOME;\n").unwrap();
    let o = check("wasm32-unknown-unknown", &entry);
    let e = stderr(&o);
    assert!(!o.status.success(), "{e}");
    assert!(e.starts_with("error[host]: `process` "), "{e}");
    done(&dir);
}

#[test]
fn a_build_for_a_target_without_a_backend_says_so() {
    let path = source("build.ts", ENV_TS);
    let out = path.with_extension("out");
    let o = tr(&[
        "build",
        "--target",
        "wasm32-unknown-unknown",
        path.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    let e = stderr(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.starts_with(
            "error: target `wasm32-unknown-unknown` is not available in this tr build (backends: "
        ),
        "{e}"
    );
    assert!(!out.exists());
    done(&path);
}

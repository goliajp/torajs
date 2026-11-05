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

//! Programs the class desugar refuses: `tr run`, `tr build` and
//! `tr check` each end with status 1 and say why on one line, and none
//! of them aborts.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str, src: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("tr-refusal-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    (dir, file)
}

/// Each of `tr run`, `tr build` and `tr check` over `src` ends with
/// status 1 and a first stderr line starting `start` and holding `has`.
fn refused(tag: &str, src: &str, start: &str, has: &str) {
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
        assert!(
            first.contains(start) && first.contains(has),
            "{tag} {args:?}: {stderr}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_field_redeclared_wider_than_ts_allows_is_a_type_error() {
    let src = "class A { x: number = 1; }\nclass B extends A { x: unknown = \"s\"; }\n\
               console.log(new B().x);\n";
    refused("unknown", src, "type error: ", "TS2416");
}

#[test]
fn a_field_redeclared_as_any_is_not_supported_yet() {
    let src = "class A { x: number = 1; }\nclass B extends A { x: any = \"s\"; }\n\
               console.log(new B().x);\n";
    refused("any", src, "not yet supported: ", "as `any`");
}

#[test]
fn a_field_declared_twice_is_a_type_error() {
    let src = "class C { x = 1; x = 2 }\nconsole.log(new C().x);\n";
    refused("twice", src, "type error: ", "TS2300");
}

#[test]
fn a_missing_abstract_override_is_a_type_error() {
    let src = "abstract class S { abstract m(): number; }\nclass T extends S {}\n\
               console.log(new T());\n";
    refused("abstract", src, "type error: ", "TS2515");
}

//! A function value called with an `any` argument for a typed parameter
//! takes its boxed entry, whose adapter hands an argument the typed body
//! cannot read to the value's all-`any` twin. A closure the value may
//! hold that gets no twin leaves the adapter nothing to hand it to, so
//! the program is refused: `tr run` and `tr build` each end with status
//! 1 and say why on one line, and neither aborts.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str, src: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("tr-fnvalue-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    (dir, file)
}

/// `tr run` and `tr build` over `src` each end with status 1 and a
/// first stderr line starting `start` and holding `has`.
fn refused(tag: &str, src: &str, start: &str, has: &str) {
    let (dir, file) = scratch(tag, src);
    let bin = dir.join("out");
    let runs: [Vec<&str>; 2] = [
        vec!["run", file.to_str().unwrap()],
        vec!["build", file.to_str().unwrap(), "-o", bin.to_str().unwrap()],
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
            first.starts_with(start) && first.contains(has),
            "{tag} {args:?}: {stderr}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_closure_that_writes_its_map_parameter_outside_gets_no_twin() {
    let src = "type Op = (m: Map<string, number>) => number;\n\
               let last: Map<string, number> = new Map();\n\
               const impl: Op = (m) => { last = m; return m.size; };\n\
               function user(fs: Op[], v: any) { const op = fs[0]; return op(v); }\n\
               console.log(user([impl], new Map([[\"a\", 1]])));\n";
    refused(
        "no-twin",
        src,
        "type error: ",
        "a function it may hold cannot take one",
    );
}

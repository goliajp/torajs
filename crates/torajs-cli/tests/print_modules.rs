//! `tr check --print-modules` names a builtin module by the specifier a
//! program writes for it, in its canonical `node:` form, whether the
//! source spells it with the scheme or without.

use std::process::Command;

#[test]
fn builtin_modules_are_named_as_node_specifiers() {
    let dir = std::env::temp_dir().join(format!("tr-print-modules-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    let src = "import { existsSync } from \"fs\";\n\
               import { join } from \"node:path\";\n\
               console.log(existsSync(join(\".\", \"x\")));\n";
    std::fs::write(&file, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["check", "--print-modules"])
        .arg(&file)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stdout}{stderr}");
    let modules: Vec<&str> = (stdout.lines())
        .filter(|l| l.starts_with('#'))
        .filter_map(|l| l.split(' ').nth(1))
        .collect();
    assert!(modules.contains(&"node:fs"), "{stdout}");
    assert!(modules.contains(&"node:path"), "{stdout}");
    assert!(!stdout.contains("builtin:"), "{stdout}");
}

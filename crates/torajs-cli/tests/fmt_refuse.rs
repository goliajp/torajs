//! `tr fmt` over a file holding a type annotation it cannot write back:
//! the file is left as it was and the command fails, naming where.

use std::process::Command;

#[test]
fn an_annotation_it_cannot_write_back_leaves_the_file_unchanged() {
    let dir = std::env::temp_dir().join(format!("tr-fmt-refuse-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    let src = "let a: i64 = 1\nlet x: number | string = a\n";
    std::fs::write(&file, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["fmt", "--write"])
        .arg(&file)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    let after = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert_eq!(after, src);
    assert!(
        stderr.contains("2:1") && stderr.contains("variable `x`"),
        "{stderr}"
    );
    assert!(!stderr.contains("__"), "{stderr}");
}

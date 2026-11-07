//! Running `tr doc` over files written to a scratch directory.

use std::path::PathBuf;
use std::process::Command;

pub fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-doc-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, src) in files {
        std::fs::write(dir.join(name), src).unwrap();
    }
    dir
}

pub fn tr_doc(dir: &PathBuf, args: &[&str]) -> String {
    let (code, stdout, stderr) = tr_doc_exit(dir, args);
    assert_eq!(code, Some(0), "tr doc failed: {stderr}");
    stdout
}

/// `tr doc` run to its end: its exit code, stdout and stderr.
pub fn tr_doc_exit(dir: &PathBuf, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("doc")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

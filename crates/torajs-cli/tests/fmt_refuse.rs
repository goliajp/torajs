//! `tr fmt` over a file holding something it cannot write back (a type
//! annotation, a statement the parser rewrote): the file is left as it
//! was and the command fails, naming where.

use std::process::{Command, Output};

/// `tr fmt --write` over `src`: the command's output and the file's
/// text afterwards.
fn fmt_write(tag: &str, src: &str) -> (Output, String) {
    let dir = std::env::temp_dir().join(format!("tr-fmt-refuse-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.ts");
    std::fs::write(&file, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["fmt", "--write"])
        .arg(&file)
        .output()
        .unwrap();
    let after = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    (out, after)
}

#[test]
fn a_rewritten_statement_leaves_the_file_unchanged() {
    let src = "let a = 1\nclass C {\n  #x = a\n}\n";
    let (out, after) = fmt_write("rewritten", src);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert_eq!(after, src);
    assert!(
        stderr.contains("2:1") && stderr.contains("rewritten statement"),
        "{stderr}"
    );
    assert!(!stderr.contains("__"), "{stderr}");
}

#[test]
fn an_annotation_it_cannot_write_back_leaves_the_file_unchanged() {
    let src = "let a: i64 = 1\nlet x: number | string = a\n";
    let (out, after) = fmt_write("ann", src);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert_eq!(after, src);
    assert!(
        stderr.contains("2:1") && stderr.contains("variable `x`"),
        "{stderr}"
    );
    assert!(!stderr.contains("__"), "{stderr}");
}

#[test]
fn an_async_function_leaves_the_file_unchanged() {
    let src = "let a = 1\nasync function f() {\n  return a\n}\nf()\n";
    let (out, after) = fmt_write("async", src);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert_eq!(after, src);
    assert!(
        stderr.contains("2:1") && stderr.contains("rewritten statement"),
        "{stderr}"
    );
}

#[test]
fn a_template_with_a_substitution_leaves_the_file_unchanged() {
    let src = "let i = 1\nlet s = String(i)\nconsole.log(`a${i}b`, s)\n";
    let (out, after) = fmt_write("template", src);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert_eq!(after, src);
    assert!(
        stderr.contains("3:1") && stderr.contains("rewritten statement"),
        "{stderr}"
    );
}

#[test]
fn a_logical_assignment_is_written_with_its_parentheses() {
    let src = "let x: any = null\nx ??= 1\nlet o: any = { y: null }\no.y ??= 2\n\
               let z: any = 0\nz ||= 1\nz &&= 2\n";
    let (out, after) = fmt_write("logical", src);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(
        after,
        "let x: any = null\nx ?? (x = 1)\nlet o: any = { y: null }\no.y ?? (o.y = 2)\n\
         let z: any = 0\nz || (z = 1)\nz && (z = 2)\n"
    );
}

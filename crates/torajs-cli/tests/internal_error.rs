//! How tr reports a failure of its own: a panic is an internal error
//! (first stderr line `internal error: <message> [<file>:<line>]`,
//! exit 70), a named feature tr does not implement yet is
//! `not yet supported: <feature>` (exit 3).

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

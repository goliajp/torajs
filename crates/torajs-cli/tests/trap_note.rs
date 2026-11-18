//! With the `trap-note` feature, `tr` writes one stderr line before a
//! SIGTRAP or SIGILL ends it, and still ends by that signal: a signal
//! the program sends itself keeps `tr run`'s exit status and stdout,
//! and so does one another process sends.

#![cfg(all(
    feature = "trap-note",
    target_arch = "aarch64",
    target_vendor = "apple"
))]

use std::io::{BufRead, BufReader};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn script(tag: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("torajs-trap-note-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.ts");
    std::fs::write(&path, src).unwrap();
    path
}

fn note_lines(err: &str) -> Vec<&str> {
    err.lines().filter(|l| l.starts_with("tr: ")).collect()
}

#[test]
fn a_program_s_own_kill_keeps_its_signal_and_writes_one_line() {
    for (name, sig) in [("SIGTRAP", 5), ("SIGILL", 4)] {
        let path = script(
            name,
            &format!(
                "console.log(\"before\");\nprocess.kill(process.pid, \"{name}\");\nconsole.log(\"after\");\n"
            ),
        );
        let out = Command::new(env!("CARGO_BIN_EXE_tr"))
            .arg("run")
            .arg(&path)
            .output()
            .unwrap();
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.signal(), Some(sig), "{name}: {err}");
        let lines = note_lines(&err);
        assert_eq!(lines.len(), 1, "{name}: {err}");
        assert!(
            lines[0].starts_with(&format!("tr: signal {name} ")),
            "{name}: {err}"
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), "before\n", "{name}");
    }
}

#[test]
fn a_sigill_from_another_process_ends_a_running_program_with_one_line() {
    let path = script(
        "busy",
        "console.log(\"ready\");\nlet n = 0;\nwhile (n >= 0) {\n  n = (n + 1) % 1000;\n}\nconsole.log(n);\n",
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("run")
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut ready = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready, "ready\n");
    let rc = Command::new("kill")
        .args(["-ILL", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(rc.success());
    let out = child.wait_with_output().unwrap();
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.signal(), Some(4), "{err}");
    let lines = note_lines(&err);
    assert_eq!(lines.len(), 1, "{err}");
    assert!(lines[0].starts_with("tr: "), "{err}");
    assert!(lines[0].contains(" SIGILL si_code="), "{err}");
}

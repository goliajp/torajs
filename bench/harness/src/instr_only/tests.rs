use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::row::{Row, fill_work};
use super::{launcher, parse, spawn};
use crate::testdir::TempDir;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn parse_reads_every_flag() {
    let a = parse(&s(&[
        "--instr-only",
        "fib40",
        "--tr",
        "/x/tr",
        "--artifact-dir",
        "/a",
        "--no-build",
        "--head-sha",
        "abc",
        "--out",
        "/o.json",
        "--no-save",
        "--repeat",
        "3",
    ]))
    .unwrap();
    assert_eq!(a.repeat, 3);
    assert_eq!(a.cases, ["fib40"]);
    assert_eq!(a.tr.as_deref(), Some(Path::new("/x/tr")));
    assert!(a.no_build && a.no_save);
    assert_eq!(a.head_sha.as_deref(), Some("abc"));
}

#[test]
fn parse_refuses_no_build_without_a_dir_and_timed_flags() {
    assert!(parse(&s(&["--instr-only", "--no-build"])).is_err());
    assert!(parse(&s(&["--instr-only", "--runs", "3"])).is_err());
    assert!(parse(&s(&["--instr-only", "--tr"])).is_err());
    assert!(parse(&s(&["--instr-only", "--repeat", "0"])).is_err());
    assert_eq!(parse(&s(&["--instr-only"])).unwrap().repeat, 1);
}

fn row(case: &str, rt: &str, instr: Option<u64>) -> Row {
    Row {
        instructions: instr,
        ..Row::new(case, rt)
    }
}

#[test]
fn work_subtracts_startup_of_the_same_runtime() {
    let mut rows = vec![
        row("startup", "torajs", Some(100)),
        row("startup", "torajs-run", Some(1000)),
        row("fib", "torajs", Some(150)),
        row("fib", "torajs-run", Some(900)),
        row("bad", "torajs", None),
    ];
    fill_work(&mut rows);
    let w: Vec<_> = rows.iter().map(|r| r.work_instructions).collect();
    assert_eq!(w, [Some(0), Some(0), Some(50), Some(-100), None]);
}

#[test]
fn work_is_none_without_a_startup_reading() {
    let mut rows = vec![
        row("startup", "torajs", None),
        row("fib", "torajs", Some(5)),
    ];
    fill_work(&mut rows);
    assert!(rows.iter().all(|r| r.work_instructions.is_none()));
}

#[test]
fn strip_active_removes_only_the_library_line() {
    let (rest, seen) = launcher::strip_active("a\nfixed-entropy active\nb\nfixed-entropy active\n");
    assert_eq!(rest, "a\nb\n");
    assert!(seen);
    let (rest, seen) = launcher::strip_active("fixed-entropy active!\n");
    assert_eq!(rest, "fixed-entropy active!\n");
    assert!(!seen);
}

#[test]
fn spawn_reports_exit_output_and_instructions() {
    let d = TempDir::new("instr-spawn");
    let (out, err) = (d.0.join("o"), d.0.join("e"));
    let argv = s(&["/bin/sh", "-c", "echo hi; echo oops >&2; exit 3"]);
    let e = spawn::run(&argv, &[], &out, &err, Duration::from_secs(5)).unwrap();
    assert_eq!(e.code, Some(3));
    assert!(e.instructions > 0 && e.cycles > 0);
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "hi\n");
    assert_eq!(std::fs::read_to_string(&err).unwrap(), "oops\n");
}

#[test]
fn spawn_timeout_kills_the_group() {
    let d = TempDir::new("instr-timeout");
    let argv = s(&["/bin/sh", "-c", "sleep 30 & wait"]);
    let t = std::time::Instant::now();
    let r = spawn::run(
        &argv,
        &[],
        &d.0.join("o"),
        &d.0.join("e"),
        Duration::from_millis(200),
    );
    assert!(r.unwrap_err().to_string().contains("timeout"));
    assert!(t.elapsed() < Duration::from_secs(3));
}

/// A program that prints where its code landed and four random bytes.
const PROBE: &str = r#"
#include <stdio.h>
#include <stdlib.h>
int main(void) {
  unsigned char b[4];
  arc4random_buf(b, 4);
  printf("%p %02x%02x%02x%02x\n", (void *)main, b[0], b[1], b[2], b[3]);
  return 0;
}
"#;

#[test]
fn launcher_fixes_entropy_and_spawn_turns_aslr_off() {
    let d = TempDir::new("instr-launch");
    let src = d.0.join("probe.c");
    std::fs::write(&src, PROBE).unwrap();
    let bin = d.0.join("probe");
    let st = Command::new("cc")
        .arg("-o")
        .arg(&bin)
        .arg(&src)
        .status()
        .unwrap();
    assert!(st.success());
    let env = launcher::env(&launcher::build(&d.0).unwrap());
    let argv = vec![bin.to_string_lossy().into_owned()];
    let read = |n: &str| {
        let (o, e) = (d.0.join(format!("{n}.o")), d.0.join(format!("{n}.e")));
        let x = spawn::run(&argv, &env, &o, &e, Duration::from_secs(5)).unwrap();
        assert_eq!(x.code, Some(0));
        let (_, seen) = launcher::strip_active(&std::fs::read_to_string(&e).unwrap());
        assert!(seen, "library not inserted");
        std::fs::read_to_string(&o).unwrap()
    };
    let (a, b) = (read("a"), read("b"));
    assert_eq!(a, b, "address or random bytes differ between runs");
    assert!(a.ends_with(" 07264564\n"), "{a}");
}

//! `tr run` of a program that uses an optional runtime library builds
//! its link config once: the program goes straight to the spawned run,
//! with no in-process link that fails first. A program that uses none
//! still links and runs in process.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

use std::path::Path;
use std::process::{Command, Output};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn run_timed(src: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("run")
        .arg(src)
        .env("TORAJS_TIME_PHASES", "1")
        .env_remove("TORAJS_RUN_SPAWN")
        .output()
        .unwrap()
}

/// How many phase lines of `stderr` carry `label`.
fn phase_count(stderr: &str, label: &str) -> usize {
    stderr
        .lines()
        .filter(|l| l.starts_with("phase ") && l.split_whitespace().nth(1) == Some(label))
        .count()
}

fn assert_links_once(case: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases");
    let o = run_timed(&dir.join(format!("{case}.ts")));
    let stderr = text(&o.stderr);
    assert!(o.status.success(), "{case}: {:?}\n{stderr}", o.status);
    let want = std::fs::read_to_string(dir.join(format!("{case}.expected"))).unwrap();
    assert_eq!(text(&o.stdout), want, "{case}");
    // the spawned run's link config has no tick of its own; the function
    // compile inside it ticks once per link config built
    assert_eq!(
        phase_count(&stderr, "compile_module_funcs"),
        1,
        "{case}\n{stderr}"
    );
    assert_eq!(
        phase_count(&stderr, "build_link_config"),
        0,
        "{case}\n{stderr}"
    );
    assert_eq!(
        phase_count(&stderr, "inproc_reserve"),
        0,
        "{case}\n{stderr}"
    );
    assert_eq!(phase_count(&stderr, "inproc_link"), 0, "{case}\n{stderr}");
}

#[test]
fn a_compression_stream_program_builds_its_link_config_once() {
    assert_links_once("cs-basic-001");
}

#[test]
fn a_decompression_stream_program_builds_its_link_config_once() {
    assert_links_once("ds-split-001");
}

#[test]
fn a_program_without_an_optional_library_still_runs_in_process() {
    let dir = std::env::temp_dir().join(format!("tr-link-once-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("hello.ts");
    std::fs::write(&src, "console.log(\"hello\");\n").unwrap();
    let o = run_timed(&src);
    std::fs::remove_dir_all(&dir).unwrap();
    let stderr = text(&o.stderr);
    assert!(o.status.success(), "{:?}\n{stderr}", o.status);
    assert_eq!(text(&o.stdout), "hello\n");
    assert_eq!(phase_count(&stderr, "build_link_config"), 1, "{stderr}");
    assert_eq!(phase_count(&stderr, "compile_module_funcs"), 1, "{stderr}");
    assert_eq!(phase_count(&stderr, "inproc_link"), 1, "{stderr}");
}

//! `tr test [paths...]`: builds each test file (`cmd_test_files`) with
//! `tr build` and runs it, one after another, then prints the report
//! over them all (`cmd_test_report`), as `node --test` does. A file runs
//! with `TORAJS_TEST_CONTEXT=child`, under which the `test` module
//! prints its tests' lines and then, instead of its own summary, its
//! counts and its failures for `tr test` to add up. With `--test-only`
//! a file runs with `TORAJS_TEST_ONLY=1` too, and then runs only its
//! tests marked `only`, as under `node --test --test-only`.
//! `--test-name-pattern` / `--test-skip-pattern` and `--test-reporter`
//! (`spec`, the default, `tap` or `dot`; one of them) are checked here
//! and passed on to each file's build, which bakes them into its `test`
//! module. `--test-reporter-destination` (`stdout`, `stderr` or a file,
//! one per reporter when given) is where the report goes.

use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

use crate::cmd_test_files::test_files;
use crate::cmd_test_report::{FileRun, Report};
use crate::test_pattern_arg::{REPORTER_FLAG, take_test_pattern};
use crate::util::rand_suffix;
use torajs_core::modules::test_patterns::TestPatterns;

const DESTINATION_FLAG: &str = "--test-reporter-destination";

pub(crate) fn run(args: &[String]) -> ExitCode {
    let start = Instant::now();
    let mut only = false;
    let mut paths: Vec<String> = Vec::new();
    // the patterns and the reporter, checked here and handed to each
    // file's build
    let mut patterns = TestPatterns::default();
    let mut forward: Vec<&str> = Vec::new();
    let (mut reporters, mut destinations) = (0, Vec::new());
    let mut i = 0;
    while i < args.len() {
        match take_test_pattern(args, &mut i, &mut patterns) {
            Some(Ok((flag, value))) => {
                reporters += usize::from(flag == REPORTER_FLAG);
                forward.extend([flag, value]);
            }
            Some(Err(e)) => return usage_error(&e),
            None => match take_destination(args, &mut i) {
                Some(Ok(d)) => destinations.push(d),
                Some(Err(e)) => return usage_error(&e),
                None => {
                    if args[i] == "--test-only" {
                        only = true;
                    } else {
                        paths.push(args[i].clone());
                    }
                    i += 1;
                }
            },
        }
    }
    if reporters > 1 {
        return usage_error("tr test takes one --test-reporter");
    }
    // node's check: a destination per reporter, or none
    if !destinations.is_empty() && destinations.len() != reporters {
        let given = if reporters == 0 {
            "[]".to_string()
        } else {
            format!("[ '{}' ]", patterns.reporter.name())
        };
        return usage_error(&format!(
            "The argument '--test-reporter' must match the number of specified \
             '{DESTINATION_FLAG}'. Received {given}"
        ));
    }
    let mut out = match destinations.first().map(String::as_str) {
        None | Some("stdout") => Box::new(std::io::stdout()) as Box<dyn Write>,
        Some("stderr") => Box::new(std::io::stderr()),
        Some(file) => match std::fs::File::create(file) {
            Ok(f) => Box::new(f),
            Err(e) => return usage_error(&format!("{file}: {e}")),
        },
    };
    let files = match test_files(&paths) {
        Ok(f) => f,
        Err(e) => return usage_error(&e),
    };
    let tr = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: cannot locate tr itself: {e}");
            return ExitCode::from(1);
        }
    };
    let dir = std::env::temp_dir().join(format!(
        "torajs-test-{}-{}",
        std::process::id(),
        rand_suffix()
    ));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("error: {}: {e}", dir.display());
        return ExitCode::from(1);
    }
    let mut report = Report::new(patterns.reporter);
    let mut text = report.head().to_string();
    for (i, file) in files.iter().enumerate() {
        let ran = run_file(&tr, file, &dir.join(format!("t{i}")), (only, &forward));
        text.push_str(&report.add(file, ran));
        // what is known so far goes out at once
        let _ = out.write_all(std::mem::take(&mut text).as_bytes());
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = out.write_all(report.summary(ms(start)).as_bytes());
    let _ = out.flush();
    if report.failed() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn usage_error(e: &str) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::from(2)
}

/// `--test-reporter-destination=<d>` or `--test-reporter-destination <d>`
/// at `args[*i]`, with `*i` moved past it; `None` when it is not there.
fn take_destination(args: &[String], i: &mut usize) -> Option<Result<String, String>> {
    let arg = args.get(*i)?.as_str();
    let value = if arg == DESTINATION_FLAG {
        *i += 1;
        match args.get(*i) {
            Some(v) => v.clone(),
            None => return Some(Err(format!("`{DESTINATION_FLAG}` requires a destination"))),
        }
    } else {
        arg.strip_prefix(DESTINATION_FLAG)?
            .strip_prefix('=')?
            .to_string()
    };
    *i += 1;
    Some(Ok(value))
}

/// `only` is `--test-only`; `flags`, the pattern and reporter flags for
/// the build.
fn run_file(tr: &Path, file: &Path, bin: &Path, (only, flags): (bool, &[&str])) -> FileRun {
    let start = Instant::now();
    let built = Command::new(tr)
        .arg("build")
        .arg(file)
        .arg("-o")
        .arg(bin)
        .args(flags)
        .stdout(Stdio::null())
        .status();
    let built = match built {
        Ok(s) if s.success() => None,
        Ok(s) => Some(s.code()),
        Err(_) => Some(None),
    };
    if let Some(code) = built {
        return FileRun {
            stdout: String::new(),
            ok: false,
            code,
            signal: None,
            ms: ms(start),
        };
    }
    let mut child = Command::new(bin);
    child.env("TORAJS_TEST_CONTEXT", "child");
    if only {
        child.env("TORAJS_TEST_ONLY", "1");
    }
    let ran = child.stdin(Stdio::null()).stderr(Stdio::inherit()).output();
    let _ = std::fs::remove_file(bin);
    match ran {
        Ok(o) => {
            use std::os::unix::process::ExitStatusExt;
            FileRun {
                stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
                ok: o.status.success(),
                code: o.status.code(),
                signal: o.status.signal(),
                ms: ms(start),
            }
        }
        Err(e) => {
            eprintln!("error: {}: {e}", bin.display());
            FileRun {
                stdout: String::new(),
                ok: false,
                code: None,
                signal: None,
                ms: ms(start),
            }
        }
    }
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_destination_takes_both_spellings() {
        let a = args(&[
            "--test-reporter-destination=out.tap",
            "--test-reporter-destination",
            "stderr",
            "--test-reporter=tap",
        ]);
        let mut i = 0;
        assert_eq!(take_destination(&a, &mut i), Some(Ok("out.tap".into())));
        assert_eq!(take_destination(&a, &mut i), Some(Ok("stderr".into())));
        assert_eq!(i, 3);
        assert_eq!(take_destination(&a, &mut i), None);
        let a = args(&["--test-reporter-destination"]);
        let mut i = 0;
        assert!(matches!(take_destination(&a, &mut i), Some(Err(_))));
    }
}

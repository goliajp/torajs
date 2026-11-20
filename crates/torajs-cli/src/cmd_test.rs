//! `tr test [paths...]`: builds each test file (`cmd_test_files`) with
//! `tr build` and runs it, one after another, then prints the `spec`
//! reporter's summary over them all, as `node --test` does. A file runs
//! with `TORAJS_TEST_CONTEXT=child`, under which the `test` module
//! prints its tests' lines and then, instead of its own summary, a line
//! of counts and its failures, each behind a `\u{1}` marker line. A file
//! that prints no counts, or counts no test, is one test named after
//! its path, which passes when the file exits with status 0; so is a
//! file that exits with a failure none of its tests reported. With
//! `--test-only` a file runs with `TORAJS_TEST_ONLY=1` too, and then
//! runs only its tests marked `only`, as under `node --test --test-only`.
//! `--test-name-pattern` / `--test-skip-pattern` are checked here and
//! passed on to each file's build, which bakes them into its `test`
//! module.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

use crate::cmd_test_files::test_files;
use crate::test_pattern_arg::take_test_pattern;
use crate::util::rand_suffix;
use torajs_core::modules::test_patterns::TestPatterns;

const COUNTS: &str = "\u{1}torajs-test ";
const FAILURE: &str = "\u{1}torajs-test-failure\n";
const NAMES: [&str; 7] = [
    "tests",
    "suites",
    "pass",
    "fail",
    "cancelled",
    "skipped",
    "todo",
];
const FAIL: usize = 3;
const CANCELLED: usize = 4;

#[derive(Default)]
struct Totals {
    counts: [u64; 7],
    failures: Vec<String>,
}

pub(crate) fn run(args: &[String]) -> ExitCode {
    let start = Instant::now();
    let mut only = false;
    let mut paths: Vec<String> = Vec::new();
    // the patterns, checked here and handed to each file's build
    let mut patterns = TestPatterns::default();
    let mut forward: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match take_test_pattern(args, &mut i, &mut patterns) {
            Some(Ok((flag, value))) => forward.extend([flag, value]),
            Some(Err(e)) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
            None => {
                if args[i] == "--test-only" {
                    only = true;
                } else {
                    paths.push(args[i].clone());
                }
                i += 1;
            }
        }
    }
    let files = match test_files(&paths) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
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
    let mut totals = Totals::default();
    for (i, file) in files.iter().enumerate() {
        let env: &[(&str, &str)] = if only {
            &[("TORAJS_TEST_CONTEXT", "child"), ("TORAJS_TEST_ONLY", "1")]
        } else {
            &[("TORAJS_TEST_CONTEXT", "child")]
        };
        let out = run_file(&tr, file, &dir.join(format!("t{i}")), &forward, env);
        print!("{}", totals.add(file, out));
    }
    let _ = std::fs::remove_dir_all(&dir);
    print!("{}", totals.summary(ms(start)));
    if totals.counts[FAIL] > 0 || totals.counts[CANCELLED] > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// What one file's run printed, whether it exited with status 0 and how
/// long it took.
pub(crate) struct FileRun {
    pub(crate) stdout: String,
    pub(crate) ok: bool,
    ms: f64,
}

/// Builds `file` to `bin` with the flags `build` and runs it with `env`
/// added to its environment.
pub(crate) fn run_file(
    tr: &Path,
    file: &Path,
    bin: &Path,
    build: &[&str],
    env: &[(&str, &str)],
) -> FileRun {
    let start = Instant::now();
    let built = Command::new(tr)
        .arg("build")
        .arg(file)
        .arg("-o")
        .arg(bin)
        // the program runs where its sources are: `import.meta` names them
        .arg("--source-paths")
        .args(build)
        .stdout(Stdio::null())
        .status();
    if !built.is_ok_and(|s| s.success()) {
        return FileRun {
            stdout: String::new(),
            ok: false,
            ms: ms(start),
        };
    }
    let mut child = Command::new(bin);
    child.envs(env.iter().copied());
    let ran = child.stdin(Stdio::null()).stderr(Stdio::inherit()).output();
    let _ = std::fs::remove_file(bin);
    let (stdout, ok) = match ran {
        Ok(o) => (
            String::from_utf8_lossy(&o.stdout).into_owned(),
            o.status.success(),
        ),
        Err(e) => {
            eprintln!("error: {}: {e}", bin.display());
            (String::new(), false)
        }
    };
    FileRun {
        stdout,
        ok,
        ms: ms(start),
    }
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

impl Totals {
    /// Takes in one file's run and gives back what to print for it.
    fn add(&mut self, file: &Path, run: FileRun) -> String {
        let (text, counts, failures) = split(&run.stdout);
        if let Some(counts) = counts.filter(|c| c[0] + c[1] > 0) {
            for (total, n) in self.counts.iter_mut().zip(counts) {
                *total += n;
            }
            self.failures.extend(failures);
            if run.ok || counts[FAIL] + counts[CANCELLED] > 0 {
                return text.to_string();
            }
        }
        // a file without tests of its own, or whose exit status says it
        // failed when its tests did not, is one more test named after its
        // path
        let name = file_name(file);
        self.counts[0] += 1;
        let line = if run.ok {
            self.counts[2] += 1;
            format!("\u{2714} {name} ({}ms)\n", run.ms)
        } else {
            self.counts[FAIL] += 1;
            let line = format!("\u{2716} {name} ({}ms)\n", run.ms);
            self.failures
                .push(format!("test at {name}:1:1\n{line}  'test failed'\n"));
            line
        };
        format!("{text}{line}")
    }

    fn summary(&self, ms: f64) -> String {
        let mut out = String::new();
        for (name, n) in NAMES.iter().zip(self.counts) {
            out.push_str(&format!("\u{2139} {name} {n}\n"));
        }
        out.push_str(&format!("\u{2139} duration_ms {ms}\n"));
        if !self.failures.is_empty() {
            let mut parts = vec!["\n\u{2716} failing tests:\n".to_string()];
            parts.extend(self.failures.iter().cloned());
            out.push_str(&parts.join("\n"));
        }
        out
    }
}

/// A child's output as the text it printed, its counts and its failures.
fn split(stdout: &str) -> (&str, Option<[u64; 7]>, Vec<String>) {
    let at = stdout
        .match_indices(COUNTS)
        .map(|(i, _)| i)
        .find(|&i| i == 0 || stdout.as_bytes()[i - 1] == b'\n');
    let Some(at) = at else {
        return (stdout, None, Vec::new());
    };
    let rest = &stdout[at + COUNTS.len()..];
    let (line, failures) = rest.split_once('\n').unwrap_or((rest, ""));
    let mut counts = [0u64; 7];
    let mut parsed = line.split(' ').map(str::parse::<u64>);
    for c in counts.iter_mut() {
        match parsed.next() {
            Some(Ok(n)) => *c = n,
            _ => return (stdout, None, Vec::new()),
        }
    }
    let failures = failures
        .split(FAILURE)
        .filter(|f| !f.is_empty())
        .map(str::to_string)
        .collect();
    (&stdout[..at], Some(counts), failures)
}

/// `file` as Node names a test file: relative to the current directory.
pub(crate) fn file_name(file: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    let file = file.strip_prefix(&cwd).unwrap_or(file);
    let p: PathBuf = (file.components())
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect();
    p.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_s_counts_and_failures_come_apart_from_its_text() {
        let out = "log\n\u{2714} a (1ms)\n\u{1}torajs-test 2 1 1 1 0 0 0\n\
                   \u{1}torajs-test-failure\n\u{2716} b (1ms)\n  [Error: x]\n";
        let (text, counts, failures) = split(out);
        assert_eq!(text, "log\n\u{2714} a (1ms)\n");
        assert_eq!(counts, Some([2, 1, 1, 1, 0, 0, 0]));
        assert_eq!(failures, ["\u{2716} b (1ms)\n  [Error: x]\n"]);
        assert_eq!(split("no counts\n"), ("no counts\n", None, Vec::new()));
    }

    #[test]
    fn a_file_failing_after_its_tests_passed_is_one_more() {
        let mut t = Totals::default();
        let run = |stdout: &str, ok| FileRun {
            stdout: stdout.to_string(),
            ok,
            ms: 2.5,
        };
        let passed = "\u{2714} p (1ms)\n\u{1}torajs-test 1 0 1 0 0 0 0\n";
        assert_eq!(
            t.add(Path::new("a.test.ts"), run(passed, false)),
            "\u{2714} p (1ms)\n\u{2716} a.test.ts (2.5ms)\n"
        );
        assert_eq!(t.counts, [2, 0, 1, 1, 0, 0, 0]);
        assert_eq!(
            t.failures,
            ["test at a.test.ts:1:1\n\u{2716} a.test.ts (2.5ms)\n  'test failed'\n"]
        );
        let failed = "\u{2716} f (1ms)\n\u{1}torajs-test 1 0 0 1 0 0 0\n";
        assert_eq!(
            t.add(Path::new("b.test.ts"), run(failed, false)),
            "\u{2716} f (1ms)\n"
        );
        assert_eq!(t.counts, [3, 0, 1, 2, 0, 0, 0]);
    }

    #[test]
    fn a_file_without_tests_is_one() {
        let mut t = Totals::default();
        let run = |ok| FileRun {
            stdout: "hi\n".to_string(),
            ok,
            ms: 2.5,
        };
        assert_eq!(
            t.add(Path::new("./a.test.ts"), run(true)),
            "hi\n\u{2714} a.test.ts (2.5ms)\n"
        );
        assert_eq!(
            t.add(Path::new("b.test.ts"), run(false)),
            "hi\n\u{2716} b.test.ts (2.5ms)\n"
        );
        assert_eq!(t.counts, [2, 0, 1, 1, 0, 0, 0]);
        assert_eq!(
            t.failures,
            ["test at b.test.ts:1:1\n\u{2716} b.test.ts (2.5ms)\n  'test failed'\n"]
        );
    }
}

//! `--code-entry PATH`: judge each case, without running it, for whether
//! it can reach the point that refuses to compile a source string at
//! run time (§19.2.1.2). The case is assembled exactly as a run would
//! assemble it; `tr build` then judges that same file under
//! `TORAJS_DISPATCH_JUDGE_DIAG=code-entry`, which prints the verdict and
//! exits before linking. `tr build` and `tr run` both pick the goal from
//! the file's extension, so the judged program is the one a run
//! executes. bun is not asked and nothing is executed.
//!
//! One line per case: `<case>\t<class>\t<road>\t<fp>\t<outcome>\t<skip>\t<msg>`,
//! `outcome` one of `judged`, `refused` (tr exits non-zero with a
//! diagnostic: the program is rejected at compile time) and `error` (a
//! signal, a panic, a timeout, a spawn failure, or output that does not
//! parse). `skip` is 1 for a case a run would not execute because a
//! harness include is not ported; it is judged all the same.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::bounded_wait::{KillTarget, wait_output_within};
use crate::verdict::Outcome;
use crate::verdict_internal::internal_error_line;

struct Sink {
    path: PathBuf,
    lines: Mutex<Vec<String>>,
}

static SINK: OnceLock<Sink> = OnceLock::new();

/// Turn the mode on: every case is judged and recorded instead of run.
pub fn enable(path: &str) {
    let _ = SINK.set(Sink {
        path: PathBuf::from(path),
        lines: Mutex::new(Vec::new()),
    });
}

pub fn active() -> bool {
    SINK.get().is_some()
}

/// Whether `idx` (in the sorted case list) falls in shard `i/N`
/// (1-based); every case does without a shard.
pub fn in_shard(shard: Option<(usize, usize)>, idx: usize) -> bool {
    shard.is_none_or(|(i, n)| idx % n == i - 1)
}

/// The first `to_run` cases, narrowed to the shard; turns the mode on
/// when `--code-entry` names a file.
pub fn select(
    cases: Vec<PathBuf>,
    to_run: usize,
    shard: Option<(usize, usize)>,
    code_entry: Option<&str>,
) -> Vec<PathBuf> {
    if let Some(path) = code_entry {
        enable(path);
    }
    (cases.into_iter().take(to_run).enumerate())
        .filter(|(i, _)| in_shard(shard, *i))
        .map(|(_, p)| p)
        .collect()
}

/// In the mode, judge the assembled case at `src` and record it. The
/// outcome returned only stands in for the case in the run's own
/// tallies, which the mode does not report.
pub fn intercept(case: &Path, tr_bin: &Path, src: &Path, skip: bool) -> Option<Outcome> {
    let sink = SINK.get()?;
    let (verdict, msg) = judge(tr_bin, src);
    let _ = std::fs::remove_file(src);
    let rel = case.strip_prefix("vendor/test262").unwrap_or(case);
    let msg = msg.replace('\t', " ");
    let row = format!("{}\t{verdict}\t{}\t{msg}", rel.display(), u8::from(skip));
    sink.lines.lock().unwrap().push(row);
    Some(Outcome::PassNegative)
}

/// Judge `src` with `tr build` in the judging mode; see [`judged`].
fn judge(tr_bin: &Path, src: &Path) -> (String, String) {
    let out_path = src.with_extension("judged");
    let failed = |outcome: &str, msg: String| (format!("-\t-\t-\t{outcome}"), msg);
    let child = std::process::Command::new(tr_bin)
        .arg("build")
        .arg(src)
        .arg("-o")
        .arg(&out_path)
        .env("TORAJS_DISPATCH_JUDGE_DIAG", "code-entry")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn();
    let child = match child {
        Ok(c) => c,
        Err(e) => return failed("error", format!("spawn: {e}")),
    };
    let waited = wait_output_within(child, KillTarget::Group, Duration::from_secs(30));
    let _ = std::fs::remove_file(&out_path);
    let out = match waited {
        Some(Ok(o)) => o,
        Some(Err(e)) => return failed("error", format!("output: {e}")),
        None => return failed("error", "timeout 30s".to_string()),
    };
    judged(&out)
}

/// `(<class>\t<road>\t<fp>\t<outcome>, <message>)` of a finished `tr build`.
fn judged(out: &std::process::Output) -> (String, String) {
    let failed = |outcome: &str, msg: String| (format!("-\t-\t-\t{outcome}"), msg);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let first = (stderr.lines())
        .find(|l| !l.starts_with("[judge]"))
        .unwrap_or("")
        .to_string();
    let verdict = (stdout.lines())
        .find_map(|l| l.strip_prefix("code_entry\t"))
        .filter(|v| v.split('\t').count() == 3);
    if let Some(line) = internal_error_line(out) {
        return failed("error", line);
    }
    match (out.status.code(), verdict) {
        (Some(0), Some(v)) => (format!("{v}\tjudged"), String::new()),
        // any other non-zero exit with a message is the compiler
        // rejecting the program
        (Some(c), None) if c != 0 && !first.is_empty() => failed("refused", first),
        (code, _) => failed("error", format!("exit {code:?}: {first}")),
    }
}

/// Write the recorded lines, sorted by case; answers how many.
pub fn finish() -> std::io::Result<usize> {
    let Some(sink) = SINK.get() else {
        return Ok(0);
    };
    let mut lines = std::mem::take(&mut *sink.lines.lock().unwrap());
    lines.sort();
    let mut text = lines.join("\n");
    if !lines.is_empty() {
        text.push('\n');
    }
    std::fs::write(&sink.path, text)?;
    Ok(lines.len())
}

/// In the mode, write the recorded lines and print the count; answers
/// whether the mode was on, in which case the run's own tallies are not
/// reported. A failed write exits 2.
pub fn report(cases: usize) -> bool {
    if !active() {
        return false;
    }
    match finish() {
        Ok(n) => println!("\ncode-entry: {n} of {cases} cases judged"),
        Err(e) => {
            eprintln!("error writing --code-entry: {e}");
            std::process::exit(2);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::judged;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{ExitStatus, Output};

    fn out(code: i32, stderr: &str) -> Output {
        Output {
            status: ExitStatus::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[test]
    fn an_internal_error_is_an_error_and_a_reject_is_refused() {
        let (v, msg) = judged(&out(70, "internal error: boom [a.rs:1]\n"));
        assert_eq!(v, "-\t-\t-\terror");
        assert_eq!(msg, "internal error: boom [a.rs:1]");
        let (v, msg) = judged(&out(3, "not yet supported: with\n"));
        assert_eq!(v, "-\t-\t-\trefused");
        assert_eq!(msg, "not yet supported: with");
        // 70 without the line is the compiler's own reject like any other
        let (v, _) = judged(&out(70, "type error: x\n"));
        assert_eq!(v, "-\t-\t-\trefused");
    }
}

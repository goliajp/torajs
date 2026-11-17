//! `tr bench [paths...]`: builds each bench file (`*.bench.ts`,
//! `*.benchmark.ts` and the other extensions `tr test` takes) with
//! `tr build --bench` and runs it, one after another. A file prints
//! vitest's table for each of its suites; its summary comes back behind
//! a marker line and is printed with every other file's at the end.
//! Each sample includes one `performance.now()` read, so a reading
//! compares with tr's own, not with another runtime's. The run fails
//! when a file does not build, or exits with a failure.

use std::process::ExitCode;

use crate::cmd_test::{file_name, run_file};
use crate::cmd_test_files::bench_files;
use crate::util::rand_suffix;

const SUMMARY: &str = "\u{1}torajs-bench-summary\n";

pub(crate) fn run(args: &[String]) -> ExitCode {
    let files = match bench_files(args) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if files.is_empty() {
        eprintln!("error: no bench files found");
        return ExitCode::from(1);
    }
    let tr = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: cannot locate tr itself: {e}");
            return ExitCode::from(1);
        }
    };
    let dir = std::env::temp_dir().join(format!(
        "torajs-bench-{}-{}",
        std::process::id(),
        rand_suffix()
    ));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("error: {}: {e}", dir.display());
        return ExitCode::from(1);
    }
    println!("\n RUN  each sample includes one clock read; compare with tr's own readings");
    let mut summary = String::new();
    let mut failed = false;
    for (i, file) in files.iter().enumerate() {
        let name = file_name(file);
        let env = [("TORAJS_BENCH_FILE", name.as_str())];
        let out = run_file(&tr, file, &dir.join(format!("b{i}")), &["--bench"], &env);
        let (text, tail) = split(&out.stdout);
        print!("{text}");
        summary.push_str(tail);
        if !out.ok {
            failed = true;
            println!("\n \u{276f} {name} failed");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    print!("\n BENCH  Summary\n\n{summary}");
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// A file's output as its tables and its summary.
fn split(stdout: &str) -> (&str, &str) {
    let at = stdout
        .match_indices(SUMMARY)
        .map(|(i, _)| i)
        .find(|&i| i == 0 || stdout.as_bytes()[i - 1] == b'\n');
    match at {
        Some(at) => (&stdout[..at], &stdout[at + SUMMARY.len()..]),
        None => (stdout, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_file_s_summary_comes_apart_from_its_tables() {
        let out = "\n \u{2713} a\n\u{1}torajs-bench-summary\n  x - a\n\n";
        assert_eq!(split(out), ("\n \u{2713} a\n", "  x - a\n\n"));
        assert_eq!(split("no marker\n"), ("no marker\n", ""));
    }
}

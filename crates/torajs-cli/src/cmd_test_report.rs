//! What `tr test` prints of its files' runs, in the reporter it was
//! given, as `node --test` does with it. Each file's run prints its own
//! lines, then a line of counts and its failures, each behind a `\u{1}`
//! marker line; the `tap` reporter puts its lines behind one more marker,
//! after what the file's code printed, and the `dot` reporter prints its
//! marks on a marker line instead. A file that prints no counts, or
//! counts no test, is one test named after its path, which passes when
//! the file exits with status 0; so is a file that exits with a failure
//! none of its tests reported.
//!
//! - `spec`: each file's lines as they are, then the counts over every
//!   file and the failures.
//! - `tap`: `TAP version 13`, then each file's output as `#` lines and
//!   its lines with its top-level tests numbered on from the files before
//!   it; the plan and the counts close it.
//! - `dot`: every file's marks, twenty to a line, then the failures; what
//!   a file's code printed is not shown.

use std::path::{Path, PathBuf};
use torajs_core::modules::test_patterns::Reporter;

const COUNTS: &str = "\u{1}torajs-test ";
const FAILURE: &str = "\u{1}torajs-test-failure\n";
const TAP: &str = "\u{1}torajs-tap\n";
const DOT: &str = "\u{1}torajs-dot ";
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
/// Node's `dot` reporter's line width when stdout is not a terminal.
const DOT_WIDTH: usize = 20;

/// What one file's run printed, how it exited and how long it took.
pub(crate) struct FileRun {
    pub(crate) stdout: String,
    pub(crate) ok: bool,
    /// the exit status, or the signal that ended it
    pub(crate) code: Option<i32>,
    pub(crate) signal: Option<i32>,
    pub(crate) ms: f64,
}

pub(crate) struct Report {
    reporter: Reporter,
    counts: [u64; 7],
    failures: Vec<String>,
    /// `tap`: the top-level tests numbered so far, and the files taken
    /// in: a file that is one test as a whole takes its place among the
    /// files as its number, as under Node
    top: u64,
    files: u64,
    /// `dot`: every file's marks so far
    marks: String,
}

impl Report {
    pub(crate) fn new(reporter: Reporter) -> Report {
        Report {
            reporter,
            counts: [0; 7],
            failures: Vec::new(),
            top: 0,
            files: 0,
            marks: String::new(),
        }
    }

    /// What the report starts with.
    pub(crate) fn head(&self) -> &'static str {
        match self.reporter {
            Reporter::Tap => "TAP version 13\n",
            _ => "",
        }
    }

    pub(crate) fn failed(&self) -> bool {
        self.counts[FAIL] > 0 || self.counts[CANCELLED] > 0
    }

    /// Takes in one file's run and gives back what to print for it.
    pub(crate) fn add(&mut self, file: &Path, run: FileRun) -> String {
        self.files += 1;
        let (text, counts, failures) = split(&run.stdout);
        let (own, lines) = self.sections(text);
        if let Some(counts) = counts.filter(|c| c[0] + c[1] > 0) {
            for (total, n) in self.counts.iter_mut().zip(counts) {
                *total += n;
            }
            self.failures.extend(failures);
            if run.ok || counts[FAIL] + counts[CANCELLED] > 0 {
                return self.lines(own, lines, None);
            }
        }
        // a file without tests of its own, or whose exit status says it
        // failed when its tests did not, is one more test named after its
        // path
        let name = file_name(file);
        self.counts[0] += 1;
        self.counts[if run.ok { 2 } else { FAIL }] += 1;
        let symbol = if run.ok { "\u{2714}" } else { "\u{2716}" };
        let line = format!("{symbol} {name} ({}ms)\n", run.ms);
        if !run.ok {
            let at = match self.reporter {
                Reporter::Spec => format!("test at {name}:1:1\n"),
                _ => String::new(),
            };
            self.failures.push(format!("{at}{line}  'test failed'\n"));
        }
        self.lines(own, lines, Some((&name, &run, line)))
    }

    /// A file's output as what its code printed and the reporter's lines.
    fn sections<'a>(&self, text: &'a str) -> (&'a str, &'a str) {
        let marker = match self.reporter {
            Reporter::Spec => return (text, ""),
            Reporter::Tap => TAP,
            Reporter::Dot => DOT,
        };
        match line_start(text, marker) {
            Some(at) => (&text[..at], &text[at + marker.len()..]),
            None => (text, ""),
        }
    }

    /// What to print of a file: its code's output, its lines and the
    /// test it is as a whole, when it is one (its name, its run and its
    /// `spec` line).
    fn lines(&mut self, own: &str, lines: &str, whole: Option<(&str, &FileRun, String)>) -> String {
        match self.reporter {
            Reporter::Spec => format!("{own}{}", whole.map(|w| w.2).unwrap_or_default()),
            Reporter::Tap => {
                let mut out = String::new();
                for line in own.split('\n').filter(|l| !l.is_empty()) {
                    out.push_str(&format!("# {}\n", tap_escape(line.trim_end_matches('\r'))));
                }
                out.push_str(&self.renumber(lines));
                if let Some((name, run, _)) = whole {
                    self.top += 1;
                    out.push_str(&tap_file_test(name, run, self.files));
                }
                out
            }
            Reporter::Dot => {
                self.marks.push_str(lines.trim_end_matches('\n'));
                if let Some((_, run, _)) = whole {
                    self.marks.push(if run.ok { '.' } else { 'X' });
                }
                String::new()
            }
        }
    }

    /// A file's `tap` lines with its top-level tests numbered on.
    fn renumber(&mut self, lines: &str) -> String {
        let mut out = String::with_capacity(lines.len());
        for line in lines.split_inclusive('\n') {
            let point = ["ok ", "not ok "].iter().find_map(|p| {
                let rest = line.strip_prefix(p)?;
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0).then(|| (*p, &rest[digits..]))
            });
            match point {
                Some((p, rest)) => {
                    self.top += 1;
                    out.push_str(&format!("{p}{}{rest}", self.top));
                }
                None => out.push_str(line),
            }
        }
        out
    }

    pub(crate) fn summary(&self, ms: f64) -> String {
        let mut out = String::new();
        match self.reporter {
            Reporter::Spec => {
                for (name, n) in NAMES.iter().zip(self.counts) {
                    out.push_str(&format!("\u{2139} {name} {n}\n"));
                }
                out.push_str(&format!("\u{2139} duration_ms {ms}\n"));
                if !self.failures.is_empty() {
                    let mut parts = vec!["\n\u{2716} failing tests:\n".to_string()];
                    parts.extend(self.failures.iter().cloned());
                    out.push_str(&parts.join("\n"));
                }
            }
            Reporter::Tap => {
                out.push_str(&format!("1..{}\n", self.top));
                for (name, n) in NAMES.iter().zip(self.counts) {
                    out.push_str(&format!("# {name} {n}\n"));
                }
                out.push_str(&format!("# duration_ms {ms}\n"));
            }
            Reporter::Dot => {
                let marks: Vec<char> = self.marks.chars().collect();
                for line in marks.chunks(DOT_WIDTH) {
                    out.extend(line);
                    if line.len() == DOT_WIDTH {
                        out.push('\n');
                    }
                }
                out.push('\n');
                if !self.failures.is_empty() {
                    out.push_str("\nFailed tests:\n\n");
                    out.push_str(&self.failures.concat());
                }
            }
        }
        out
    }
}

/// A file that is one test as a whole, as the `tap` reporter writes it.
fn tap_file_test(name: &str, run: &FileRun, n: u64) -> String {
    let name = tap_escape(name);
    let status = if run.ok { "ok" } else { "not ok" };
    let mut out = format!(
        "# Subtest: {name}\n{status} {n} - {name}\n  ---\n  duration_ms: {}\n  type: 'test'\n",
        run.ms
    );
    if !run.ok {
        let or_none = |v: Option<String>| v.unwrap_or_else(|| "~".to_string());
        out.push_str(&format!(
            "  failureType: 'testCodeFailure'\n  exitCode: {}\n  signal: {}\n  error: 'test failed'\n  code: 'ERR_TEST_FAILURE'\n",
            or_none(run.code.map(|c| c.to_string())),
            or_none(run.signal.map(|s| format!("'{}'", signal_name(s)))),
        ));
    }
    out.push_str("  ...\n");
    out
}

/// The name Node gives the signal `n`.
fn signal_name(n: i32) -> String {
    const NAMES: [(i32, &str); 12] = [
        (1, "SIGHUP"),
        (2, "SIGINT"),
        (3, "SIGQUIT"),
        (4, "SIGILL"),
        (5, "SIGTRAP"),
        (6, "SIGABRT"),
        (8, "SIGFPE"),
        (9, "SIGKILL"),
        (10, "SIGBUS"),
        (11, "SIGSEGV"),
        (13, "SIGPIPE"),
        (15, "SIGTERM"),
    ];
    (NAMES.iter().find(|(k, _)| *k == n))
        .map(|(_, s)| s.to_string())
        .unwrap_or_else(|| n.to_string())
}

/// Node's escape of a TAP line's text, in its order: a backslash an
/// earlier escape wrote is doubled too.
fn tap_escape(s: &str) -> String {
    let pairs = [
        ("\u{8}", "\\b"),
        ("\u{c}", "\\f"),
        ("\t", "\\t"),
        ("\n", "\\n"),
        ("\r", "\\r"),
        ("\u{b}", "\\v"),
        ("\\", "\\\\"),
        ("#", "\\#"),
    ];
    let mut out = s.to_string();
    for (from, to) in pairs {
        out = out.replace(from, to);
    }
    out
}

/// Where `marker` starts a line of `text`.
fn line_start(text: &str, marker: &str) -> Option<usize> {
    text.match_indices(marker)
        .map(|(i, _)| i)
        .find(|&i| i == 0 || text.as_bytes()[i - 1] == b'\n')
}

/// A child's output as the text it printed, its counts and its failures.
fn split(stdout: &str) -> (&str, Option<[u64; 7]>, Vec<String>) {
    let Some(at) = line_start(stdout, COUNTS) else {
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
fn file_name(file: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    let file = file.strip_prefix(&cwd).unwrap_or(file);
    let p: PathBuf = (file.components())
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect();
    p.to_string_lossy().into_owned()
}

#[cfg(test)]
#[path = "cmd_test_report_tests.rs"]
mod tests;

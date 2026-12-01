//! tr execution + outcome classification for the test262 runner.
//!
//! Three judgment paths (takagi 2026-06-13 — "bun 没过我们也要试",
//! a bun failure is never by itself a reason to skip):
//!
//! - **oracle** — bun passed; tr must match exit 0 + stdout byte-equal
//!   (the legacy path).
//! - **negative** — the case's frontmatter declares an EXPECTED error
//!   (phase parse/early/resolution/runtime). bun is not consulted at
//!   all: the frontmatter is the oracle. tr passes by rejecting in
//!   the matching phase. `not yet supported:` / `import error:`
//!   rejects do NOT count as a pass (tr didn't *recognize* the error,
//!   it just lacks the feature) — those stay `incompatible`
//!   (`negative-unsupported`). Compile-time `type error:` on a
//!   runtime-phase case is recorded as `negative-static-reject`:
//!   tr's static typing legitimately hoists many spec runtime
//!   TypeErrors to compile time, which is a by-design divergence,
//!   not a bug.
//! - **no-oracle** — positive case but bun itself failed. test262
//!   positive cases self-validate through the assert harness, so
//!   tr exit 0 = pass (`PassNoOracle`); a tr failure classifies
//!   through the same subset-boundary table with a `no-oracle:`
//!   kind prefix so the breakdown stays attributable.

pub use crate::bounded_wait::run_tr;
pub use crate::verdict_internal::Outcome;
use crate::verdict_internal::internal_error_bug;

/// Subset-boundary stderr prefixes — tr deliberately rejecting
/// out-of-subset syntax / surface. Read on the line [`verdict_line`]
/// picks, not on whatever stderr starts with.
pub fn incompat_kind(first_line: &str) -> Option<&'static str> {
    [
        "lex error",
        "parse error",
        "type error",
        "not yet supported",
        "import error",
        "compile error",
    ]
    .into_iter()
    .find(|k| {
        first_line
            .strip_prefix(k)
            .is_some_and(|r| r.starts_with(':'))
    })
}

/// Compile-time rejects that count as tr *recognizing* an error
/// (negative parse-phase pass), as opposed to lacking the feature.
fn is_recognized_compile_reject(kind: &str) -> bool {
    matches!(
        kind,
        "lex error" | "parse error" | "type error" | "compile error"
    )
}

fn first_stderr_line(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .next()
        .unwrap_or("(no stderr)")
        .to_string()
}

/// The line a run is classified by: the first one that is not part of
/// a warning. tr prints the check's warnings before it lowers the
/// program, so a lowering that refuses it (`not yet supported: …`)
/// prints its reject after them, not on the first line. A warning is
/// a `warning: ` line or a `warning[code]: ` head with its indented
/// `  --> …` continuation lines. A run that printed nothing else falls
/// back to the first line. Known misread: a line that starts with
/// whitespace right after a warning but is not part of it is skipped as
/// a continuation; tr's reject lines never start with whitespace.
fn verdict_line(out: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut in_warning = false;
    let line = stderr.lines().find(|l| {
        if l.starts_with("warning:") || l.starts_with("warning[") {
            in_warning = true;
            return false;
        }
        !(l.trim().is_empty() || (in_warning && l.starts_with(char::is_whitespace)))
    });
    line.map_or_else(|| first_stderr_line(out), str::to_string)
}

/// The line a BUG is attributed to.
///
/// tr prints its compile diagnostics before it runs the program, and
/// `warning: unknown identifier <n>` is a routine one: a case that
/// reads a deliberately-undeclared name (every `assert.throws(
/// ReferenceError, () => { u; })`) emits it and then fails for some
/// completely different reason. Recording the FIRST line put 6193 of
/// the bug rows under that warning with their real cause invisible —
/// a measurement device reporting its own noise. The recorded message
/// prefers the first `error:` line and otherwise falls back to the
/// line the run was classified by.
fn failure_line(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .find(|l| l.trim_start().starts_with("error:"))
        .map(str::to_string)
        .unwrap_or_else(|| verdict_line(out))
}

/// How a failed run ended: `exit <n>` for a status the program (or tr)
/// returned, `signal <n>` for a process the signal killed. `tr run`
/// ends by the program's own signal whether the program ran in process
/// or as a child, so a crash is `signal 11`, never `exit 139`. The
/// guard's SIGKILL at the deadline never reaches here: [`run_tr`]
/// reports it as `tr-timeout`.
fn end_kind(status: &std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("exit {code}"),
        (None, Some(sig)) => format!("signal {sig}"),
        (None, None) => format!("ended {status}"),
    }
}

/// Judge a `negative:` case — the expected-error phase is the oracle.
pub fn judge_negative(phase: &str, expected_type: &str, out: &std::process::Output) -> Outcome {
    if out.status.success() {
        return Outcome::Bug {
            kind: "negative-expected-error-but-passed".to_string(),
            msg: format!("expected {phase}-phase {expected_type}, tr exited 0"),
        };
    }
    // a crash raised no error at all, so it matches no phase
    if out.status.code().is_none() {
        return Outcome::Bug {
            kind: format!("negative-{}", end_kind(&out.status)),
            msg: format!("expected {phase}-phase {expected_type}, tr ended by a signal"),
        };
    }
    if let Some(bug) = internal_error_bug(out, "negative-") {
        return bug;
    }
    let first_line = verdict_line(out);
    let compile_kind = incompat_kind(&first_line);
    match phase {
        "parse" | "early" => match compile_kind {
            Some(k) if is_recognized_compile_reject(k) => Outcome::PassNegative,
            Some(_) => Outcome::Incompatible {
                kind: "negative-unsupported".to_string(),
                msg: first_line,
            },
            // Runtime-stage failure on a parse-phase case: tr
            // accepted source it should have rejected.
            None => Outcome::Bug {
                kind: "negative-phase-mismatch".to_string(),
                msg: format!(
                    "expected {phase}-phase reject, got runtime failure: {}",
                    failure_line(out)
                ),
            },
        },
        "runtime" => match compile_kind {
            // Failed at runtime as expected (no compile-stage prefix).
            None => Outcome::PassNegative,
            Some("not yet supported") | Some("import error") => Outcome::Incompatible {
                kind: "negative-unsupported".to_string(),
                msg: first_line,
            },
            // Static typing hoisting a spec runtime error to compile
            // time — by-design divergence, attributable bucket.
            Some(_) => Outcome::Incompatible {
                kind: "negative-static-reject".to_string(),
                msg: first_line,
            },
        },
        // Module resolution phase. Only the resolver's own
        // ResolveExport verdict counts as a pass — the marker is the
        // `module resolution failure` message `static_resolution.rs`
        // composes under the CLI's `import error:` prefix. Every
        // other reject (path not found, unsupported surface, a
        // checker error the case tripped for the wrong reason) stays
        // incompatible: crediting them would be metric inflation —
        // the reject exists but not via the semantics under test.
        _ => match compile_kind {
            Some("import error") if first_line.contains("module resolution failure") => {
                Outcome::PassNegative
            }
            // InnerModuleLoading — a requested module whose
            // attributes the host does not support is a resolution-phase
            // SyntaxError; tr raises it while parsing the importer.
            Some("parse error") if first_line.contains("AllImportAttributesSupported fails") => {
                Outcome::PassNegative
            }
            Some(_) | None => Outcome::Incompatible {
                kind: "negative-unsupported".to_string(),
                msg: format!("phase {phase}: {first_line}"),
            },
        },
    }
}

/// `flags: [async]` completion marker (test262 doneprintHandle.js
/// protocol): the harness's `$DONE` prints this on success. An async
/// case's process exit code is meaningless — a dropped promise chain
/// exits 0 without ever completing — so pass judgment keys on the
/// marker, never on exit status alone.
pub const ASYNC_COMPLETE: &str = "Test262:AsyncTestComplete";
/// `$DONE(error)` failure marker prefix.
pub const ASYNC_FAILURE: &str = "Test262:AsyncTestFailure";

/// True iff stdout signals a clean async completion: the complete
/// marker present and no failure marker (a failed-then-completed run
/// is still a failure).
pub fn async_completed(stdout: &[u8]) -> bool {
    let s = String::from_utf8_lossy(stdout);
    s.contains(ASYNC_COMPLETE) && !s.contains(ASYNC_FAILURE)
}

/// The banner tr's unhandled-rejection report starts with; a throw
/// nobody caught reads `error: uncaught ` instead.
const UNHANDLED_REJECTION: &str = "error: unhandled rejection: ";

/// INTERPRETING.md, "Test Results": a test fails by generating an
/// uncaught exception, and passes when execution completes without
/// one. A promise rejected with no handler is not an exception the
/// script's evaluation threw, so a run whose only failure is such a
/// rejection completed: it exits 1 (tr, like bun and node, reports
/// the rejection at exit) with nothing on stderr but the rejection
/// banners and compile warnings. Any other line, any other status or
/// a signal is a failure as before.
fn only_unhandled_rejections(out: &std::process::Output) -> bool {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut lines = stderr.lines().filter(|l| !l.is_empty()).peekable();
    out.status.code() == Some(1)
        && lines.peek().is_some()
        && lines.all(|l| l.starts_with(UNHANDLED_REJECTION) || l.starts_with("warning: "))
        && stderr.contains(UNHANDLED_REJECTION)
}

/// Judge a positive case bun itself failed on: the assert harness
/// self-validates, so exit 0 is a pass. Failures classify through
/// the subset table with a `no-oracle:` prefix. Async cases
/// additionally require the `$DONE` completion marker — exit 0 with
/// no marker means the promise machinery never drove the callback,
/// which is a bug, not a pass (no-metric-inflation).
pub fn judge_no_oracle(out: &std::process::Output, is_async: bool) -> Outcome {
    if out.status.success() && is_async && !async_completed(&out.stdout) {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let (kind, msg) = match stdout.lines().find(|l| l.starts_with(ASYNC_FAILURE)) {
            Some(fail_line) => ("no-oracle:async-failure", fail_line.to_string()),
            None => (
                "no-oracle:async-incomplete",
                format!("exit 0 without {ASYNC_COMPLETE}"),
            ),
        };
        return Outcome::Bug {
            kind: kind.to_string(),
            msg,
        };
    }
    if out.status.success() || (!is_async && only_unhandled_rejections(out)) {
        return Outcome::PassNoOracle;
    }
    if let Some(bug) = internal_error_bug(out, "no-oracle:") {
        return bug;
    }
    let first_line = verdict_line(out);
    if let Some(kind) = incompat_kind(&first_line) {
        return Outcome::Incompatible {
            kind: format!("no-oracle:{kind}"),
            msg: first_line,
        };
    }
    Outcome::Bug {
        kind: format!("no-oracle:{}", end_kind(&out.status)),
        msg: failure_line(out),
    }
}

/// Judge a positive case with a live bun oracle (legacy path).
///
/// `is_async` splits the one bucket this path used to collapse. An
/// async case that exits 0 with stdout unlike bun's can be three
/// different things — an assertion that threw and printed the failure
/// marker, a promise chain that never drove `$DONE` at all, or output
/// that differs for some ordinary reason — and all three arrived here
/// as `stdout-mismatch` carrying the `(no stderr)` placeholder,
/// because the failure marker goes to STDOUT and `failure_line` reads
/// stderr.
///
/// [`judge_no_oracle`] has always made this split, with the
/// no-metric-inflation note above it. The same question was being
/// answered two ways depending on whether bun happened to complete,
/// which made the collapsed bucket unusable as a progress measure:
/// 146 cases sat in it at rotation 696 and nothing could say how many
/// were failing assertions rather than silent exits.
///
/// The verdict itself does not move — `Pass` is still byte equality,
/// and every case that was a `Bug` stays one. Only the bucket gets
/// its name back.
pub fn judge_oracle(out: &std::process::Output, bun_stdout: &[u8], is_async: bool) -> Outcome {
    if out.status.success() && out.stdout == bun_stdout {
        return Outcome::Pass;
    }
    if let Some(bug) = internal_error_bug(out, "") {
        return bug;
    }
    let first_line = verdict_line(out);
    if let Some(kind) = incompat_kind(&first_line) {
        return Outcome::Incompatible {
            kind: kind.to_string(),
            msg: first_line,
        };
    }
    if !out.status.success() {
        return Outcome::Bug {
            kind: end_kind(&out.status),
            msg: failure_line(out),
        };
    }
    if is_async && !async_completed(&out.stdout) {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let (kind, msg) = match stdout.lines().find(|l| l.starts_with(ASYNC_FAILURE)) {
            Some(fail_line) => ("async-failure", fail_line.to_string()),
            None => (
                "async-incomplete",
                format!("exit 0 without {ASYNC_COMPLETE}"),
            ),
        };
        return Outcome::Bug {
            kind: kind.to_string(),
            msg,
        };
    }
    Outcome::Bug {
        kind: "stdout-mismatch".to_string(),
        msg: failure_line(out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn bug_message_skips_a_leading_warning() {
        // The routine shape: a compile warning about a name the
        // program deliberately leaves undeclared, then the real
        // failure. The row must carry the failure.
        let o = out(
            1,
            "warning: unknown identifier `u`\nerror: uncaught TypeError: nope\n",
        );
        assert!(matches!(
            judge_oracle(&o, b"", false),
            Outcome::Bug { msg, .. } if msg == "error: uncaught TypeError: nope"
        ));
    }

    #[test]
    fn a_run_whose_only_failure_is_an_unhandled_rejection_passes() {
        let o = out(1, "error: unhandled rejection: TypeError: nope\n");
        assert!(matches!(judge_no_oracle(&o, false), Outcome::PassNoOracle));
        let o = out(
            1,
            "warning: unknown identifier `u`\nerror: unhandled rejection: 5\n",
        );
        assert!(matches!(judge_no_oracle(&o, false), Outcome::PassNoOracle));
    }

    #[test]
    fn an_uncaught_throw_beside_a_rejection_still_fails() {
        let o = out(
            1,
            "error: unhandled rejection: 5\nerror: uncaught Test262Error: wrong\n",
        );
        assert!(matches!(judge_no_oracle(&o, false), Outcome::Bug { .. }));
        let o = out(1, "error: uncaught Test262Error: wrong\n");
        assert!(matches!(judge_no_oracle(&o, false), Outcome::Bug { .. }));
        let o = out(2, "error: unhandled rejection: 5\n");
        assert!(matches!(judge_no_oracle(&o, false), Outcome::Bug { .. }));
        let o = out(1, "");
        assert!(matches!(judge_no_oracle(&o, false), Outcome::Bug { .. }));
    }

    #[test]
    fn an_async_case_never_passes_on_a_rejection_alone() {
        let o = out(1, "error: unhandled rejection: 5\n");
        assert!(matches!(judge_no_oracle(&o, true), Outcome::Bug { .. }));
    }

    #[test]
    fn a_reject_after_a_warning_is_incompatible() {
        let o = out(
            3,
            "warning: assignment to const `x` throws at run time\n\
             not yet supported: the Proxy constructor read as a value\n",
        );
        assert!(matches!(
            judge_oracle(&o, b"", false),
            Outcome::Incompatible { kind, msg }
                if kind == "not yet supported"
                    && msg == "not yet supported: the Proxy constructor read as a value"
        ));
    }

    // the shape a test262 case reading the Proxy constructor prints:
    // the reject is the first line that is not a warning, not the second
    #[test]
    fn a_reject_after_several_warnings_is_incompatible() {
        let o = out(
            3,
            "warning: unknown identifier `Atomics`\n\
             warning: unknown identifier `Intl`\n\
             warning: unknown identifier `SharedArrayBuffer`\n\
             warning: unknown identifier `Temporal`\n\
             not yet supported: the Proxy constructor read as a value\n",
        );
        assert!(matches!(
            judge_no_oracle(&o, false),
            Outcome::Incompatible { kind, .. } if kind == "no-oracle:not yet supported"
        ));
        assert!(matches!(
            judge_negative("runtime", "TypeError", &o),
            Outcome::Incompatible { kind, .. } if kind == "negative-unsupported"
        ));
    }

    #[test]
    fn only_warnings_classify_by_the_first_line() {
        let o = out(
            3,
            "warning: unknown identifier `u`\nwarning: unknown identifier `v`\n",
        );
        assert!(matches!(
            judge_oracle(&o, b"", false),
            Outcome::Bug { kind, msg }
                if kind == "exit 3" && msg == "warning: unknown identifier `u`"
        ));
    }

    #[test]
    fn a_reject_on_the_first_line_is_unchanged() {
        let o = out(
            3,
            "not yet supported: the Proxy constructor read as a value\n\
             warning: unknown identifier `u`\n",
        );
        assert!(matches!(
            judge_oracle(&o, b"", false),
            Outcome::Incompatible { kind, msg }
                if kind == "not yet supported"
                    && msg == "not yet supported: the Proxy constructor read as a value"
        ));
    }

    // a coded warning prints its indented `  --> file:line:col`,
    // `available on:` and `hint:` lines before the reject
    #[test]
    fn a_reject_after_a_coded_warning_and_its_continuation_is_incompatible() {
        let o = out(
            3,
            "warning[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)\n  \
             --> x.js:1:1\n  \
             available on: aarch64-apple-darwin (native)\n  \
             hint: split by target with package.json \"imports\":\n        \
             { \"#env\": { \"node\": \"./env.native.ts\", \"default\": \"./env.portable.ts\" } }\n\
             not yet supported: the Proxy constructor read as a value\n",
        );
        assert!(matches!(
            judge_oracle(&o, b"", false),
            Outcome::Incompatible { kind, msg }
                if kind == "not yet supported"
                    && msg == "not yet supported: the Proxy constructor read as a value"
        ));
    }

    // the reject's own indented lines are not part of the warning and do
    // not replace the reject
    #[test]
    fn a_reject_keeps_its_place_ahead_of_its_own_continuation() {
        let o = out(
            3,
            "warning[host]: `process` is not available on target wasm32-unknown-unknown (profile freestanding)\n  \
             --> x.js:1:1\n\
             not yet supported: the Proxy constructor read as a value\n  \
             --> x.js:2:9\n",
        );
        assert!(matches!(
            judge_oracle(&o, b"", false),
            Outcome::Incompatible { kind, msg }
                if kind == "not yet supported"
                    && msg == "not yet supported: the Proxy constructor read as a value"
        ));
    }

    #[test]
    fn bug_message_falls_back_to_the_first_line() {
        let o = out(139, "");
        assert!(
            matches!(judge_oracle(&o, b"", false), Outcome::Bug { msg, .. } if msg == "(no stderr)")
        );
    }

    // The three shapes the oracle path used to collapse into one
    // `stdout-mismatch` / `(no stderr)` row. The marker goes to
    // STDOUT, which is why the stderr-reading fallback had nothing to
    // say about any of them.
    #[test]
    fn async_assertion_failure_names_itself() {
        let o = out_stdout(0, "Test262:AsyncTestFailure:Test262Error: wrong value\n");
        assert!(matches!(
            judge_oracle(&o, ASYNC_COMPLETE.as_bytes(), true),
            Outcome::Bug { kind, msg }
                if kind == "async-failure" && msg.contains("wrong value")
        ));
    }

    #[test]
    fn async_never_completing_names_itself() {
        let o = out_stdout(0, "");
        assert!(matches!(
            judge_oracle(&o, ASYNC_COMPLETE.as_bytes(), true),
            Outcome::Bug { kind, msg }
                if kind == "async-incomplete" && msg.contains(ASYNC_COMPLETE)
        ));
    }

    // The split must not reach a case that is not async, or a plain
    // stdout difference would start reporting itself as a promise
    // that never settled.
    #[test]
    fn a_sync_stdout_difference_is_still_stdout_mismatch() {
        let o = out_stdout(0, "7\n");
        assert!(matches!(
            judge_oracle(&o, b"8\n", false),
            Outcome::Bug { kind, .. } if kind == "stdout-mismatch"
        ));
    }

    // An async case that DID complete and still differs is an
    // ordinary mismatch — the marker is present, so neither async
    // bucket applies.
    #[test]
    fn a_completed_async_case_that_differs_is_not_bucketed_as_async() {
        let o = out_stdout(0, &format!("extra\n{ASYNC_COMPLETE}\n"));
        assert!(matches!(
            judge_oracle(&o, ASYNC_COMPLETE.as_bytes(), true),
            Outcome::Bug { kind, .. } if kind == "stdout-mismatch"
        ));
    }

    fn killed_by(sig: i32) -> Output {
        Output {
            status: ExitStatus::from_raw(sig),
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    }

    // a crash is judged by the signal that ended tr, and a program that
    // exits 139 on its own is not mistaken for one
    #[test]
    fn a_signal_death_is_its_own_bucket() {
        assert!(matches!(
            judge_oracle(&killed_by(11), b"", false),
            Outcome::Bug { kind, .. } if kind == "signal 11"
        ));
        assert!(matches!(
            judge_no_oracle(&killed_by(6), false),
            Outcome::Bug { kind, .. } if kind == "no-oracle:signal 6"
        ));
        assert!(matches!(
            judge_oracle(&out(139, ""), b"", false),
            Outcome::Bug { kind, .. } if kind == "exit 139"
        ));
    }

    // a runtime-phase case passes by throwing, and a segfault throws nothing
    #[test]
    fn a_crash_is_not_a_negative_pass() {
        assert!(matches!(
            judge_negative("runtime", "TypeError", &killed_by(11)),
            Outcome::Bug { kind, .. } if kind == "negative-signal 11"
        ));
    }

    #[test]
    fn negative_parse_recognized_reject_passes() {
        let o = out(1, "parse error: unexpected token");
        assert!(matches!(
            judge_negative("parse", "SyntaxError", &o),
            Outcome::PassNegative
        ));
    }

    #[test]
    fn negative_parse_unsupported_is_incompatible() {
        let o = out(3, "not yet supported: labeled statement");
        assert!(matches!(
            judge_negative("parse", "SyntaxError", &o),
            Outcome::Incompatible { kind, .. } if kind == "negative-unsupported"
        ));
    }

    #[test]
    fn negative_resolution_unsupported_attribute_passes() {
        let o = out(
            1,
            "parse error: SyntaxError: AllImportAttributesSupported fails on import attribute `k` at 3",
        );
        assert!(matches!(
            judge_negative("resolution", "SyntaxError", &o),
            Outcome::PassNegative
        ));
        let other = out(1, "parse error: unexpected token");
        assert!(matches!(
            judge_negative("resolution", "SyntaxError", &other),
            Outcome::Incompatible { .. }
        ));
    }

    #[test]
    fn negative_runtime_static_reject_attributed() {
        let o = out(1, "type error: cannot read property of undefined");
        assert!(matches!(
            judge_negative("runtime", "TypeError", &o),
            Outcome::Incompatible { kind, .. } if kind == "negative-static-reject"
        ));
    }

    #[test]
    fn negative_runtime_failure_passes() {
        let o = out(1, "TypeError: boom");
        assert!(matches!(
            judge_negative("runtime", "TypeError", &o),
            Outcome::PassNegative
        ));
    }

    #[test]
    fn negative_exit_zero_is_bug() {
        let o = out(0, "");
        assert!(matches!(
            judge_negative("parse", "SyntaxError", &o),
            Outcome::Bug { kind, .. } if kind == "negative-expected-error-but-passed"
        ));
    }

    #[test]
    fn no_oracle_exit_zero_passes() {
        let o = out(0, "");
        assert!(matches!(judge_no_oracle(&o, false), Outcome::PassNoOracle));
    }

    #[test]
    fn no_oracle_subset_reject_prefixed() {
        let o = out(3, "not yet supported: generators");
        assert!(matches!(
            judge_no_oracle(&o, false),
            Outcome::Incompatible { kind, .. } if kind == "no-oracle:not yet supported"
        ));
    }

    fn out_stdout(code: i32, stdout: &str) -> Output {
        Output {
            status: ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    #[test]
    fn async_exit_zero_without_marker_is_bug() {
        let o = out_stdout(0, "");
        assert!(matches!(
            judge_no_oracle(&o, true),
            Outcome::Bug { kind, .. } if kind == "no-oracle:async-incomplete"
        ));
    }

    #[test]
    fn async_failure_marker_is_bug() {
        let o = out_stdout(0, "Test262:AsyncTestFailure:Test262Error: boom\n");
        assert!(matches!(
            judge_no_oracle(&o, true),
            Outcome::Bug { kind, .. } if kind == "no-oracle:async-failure"
        ));
    }

    #[test]
    fn async_complete_marker_passes() {
        let o = out_stdout(0, "Test262:AsyncTestComplete\n");
        assert!(matches!(judge_no_oracle(&o, true), Outcome::PassNoOracle));
    }

    #[test]
    fn async_complete_after_failure_still_fails() {
        let o = out_stdout(0, "Test262:AsyncTestFailure:X\nTest262:AsyncTestComplete\n");
        assert!(!async_completed(&o.stdout));
    }
}

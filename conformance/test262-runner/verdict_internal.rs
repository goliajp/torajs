//! The outcome a case ends in, the label a verdict file records for it,
//! and how a failed run is read as a compiler internal error.
//!
//! tr reports a panic in the compiler as `internal error: <message>
//! [<file>:<line>]` on stderr and exits 70. That is a bug in tr, never a
//! feature tr declines, so it must not land in the incompatible bucket
//! the way the `not yet supported:` prefix does, and on a negative case
//! it must not pass as the expected error. A program `tr run` executes
//! may exit 70 on its own, so both the status and the line are required.

/// Per-case verdict. `Pass` = oracle-matched; `PassNoOracle` /
/// `PassNegative` = self-validated (see the `verdict` module doc).
#[derive(Debug, Clone)]
pub enum Outcome {
    Pass,
    PassNoOracle,
    PassNegative,
    Bug { kind: String, msg: String },
    Incompatible { kind: String, msg: String },
    HarnessError { msg: String },
}

impl Outcome {
    /// The bucket a `--dump-verdicts` line records: `<bucket>[:<kind>]`.
    pub fn label(&self) -> String {
        match self {
            Outcome::Pass => "pass".to_string(),
            Outcome::PassNoOracle => "pass-no-oracle".to_string(),
            Outcome::PassNegative => "pass-negative".to_string(),
            Outcome::Incompatible { kind, .. } => format!("incompatible:{kind}"),
            Outcome::Bug { kind, .. } => format!("bug:{kind}"),
            Outcome::HarnessError { .. } => "harness-error".to_string(),
        }
    }
}

/// The exit status tr ends with on an internal error.
pub const INTERNAL_ERROR_EXIT: i32 = 70;

const INTERNAL_ERROR_PREFIX: &str = "internal error:";

/// The kind every internal-error bug carries, after its path prefix
/// (`no-oracle:`, `negative-`).
pub const INTERNAL_ERROR_KIND: &str = "internal-error";

/// The `internal error:` line of a run that ended in one; `None` for any
/// other run. Any stderr line counts, since compile warnings may come
/// first.
pub fn internal_error_line(out: &std::process::Output) -> Option<String> {
    if out.status.code() != Some(INTERNAL_ERROR_EXIT) {
        return None;
    }
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .find(|l| l.starts_with(INTERNAL_ERROR_PREFIX))
        .map(str::to_string)
}

/// The bug an internal error is judged as, its kind prefixed with
/// `prefix`; `None` when the run did not end in one.
pub fn internal_error_bug(out: &std::process::Output, prefix: &str) -> Option<Outcome> {
    internal_error_line(out).map(|msg| Outcome::Bug {
        kind: format!("{prefix}{INTERNAL_ERROR_KIND}"),
        msg,
    })
}

/// How many of `bugs` (`(case, kind, msg)`) are internal errors.
pub fn count_internal_errors(bugs: &[(std::path::PathBuf, String, String)]) -> usize {
    (bugs.iter())
        .filter(|(_, kind, _)| is_internal_error_kind(kind))
        .count()
}

/// Whether a bug kind is one of the internal-error kinds.
pub fn is_internal_error_kind(kind: &str) -> bool {
    kind.ends_with(INTERNAL_ERROR_KIND)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::{judge_negative, judge_no_oracle, judge_oracle};
    use std::os::unix::process::ExitStatusExt;
    use std::process::{ExitStatus, Output};

    fn out(code: i32, stderr: &str) -> Output {
        Output {
            status: ExitStatus::from_raw(code << 8),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    const PANIC: &str = "internal error: ssa-lower: unknown ident `f` [crates/torajs-core/src/ssa_lower_ident.rs:478]\n";

    fn label(o: Outcome) -> String {
        o.label()
    }

    #[test]
    fn an_internal_error_is_a_bug_on_every_path() {
        let o = out(70, PANIC);
        assert_eq!(label(judge_oracle(&o, b"", false)), "bug:internal-error");
        assert_eq!(
            label(judge_no_oracle(&o, false)),
            "bug:no-oracle:internal-error"
        );
        let after_warning = out(70, &format!("warning: unknown identifier `u`\n{PANIC}"));
        assert!(matches!(
            judge_oracle(&after_warning, b"", false),
            Outcome::Bug { kind, msg } if kind == "internal-error" && msg.ends_with("ssa_lower_ident.rs:478]")
        ));
    }

    // without the check a runtime-phase case would pass on a panic,
    // since the panic line carries no compile-stage prefix
    #[test]
    fn an_internal_error_never_passes_a_negative_case() {
        let o = out(70, PANIC);
        for phase in ["parse", "early", "runtime", "resolution"] {
            assert_eq!(
                label(judge_negative(phase, "SyntaxError", &o)),
                "bug:negative-internal-error",
                "phase {phase}"
            );
        }
    }

    #[test]
    fn a_real_runtime_negative_pass_still_passes() {
        let o = out(1, "error: uncaught TypeError: boom\n");
        assert!(matches!(
            judge_negative("runtime", "TypeError", &o),
            Outcome::PassNegative
        ));
        // a program that exits 70 itself is not an internal error
        let own = out(70, "error: uncaught TypeError: boom\n");
        assert!(matches!(
            judge_negative("runtime", "TypeError", &own),
            Outcome::PassNegative
        ));
    }

    #[test]
    fn the_unsupported_prefix_stays_incompatible() {
        let o = out(
            3,
            "not yet supported: Object.groupBy over a non-array iterable\n",
        );
        assert_eq!(
            label(judge_oracle(&o, b"", false)),
            "incompatible:not yet supported"
        );
        assert_eq!(
            label(judge_no_oracle(&o, false)),
            "incompatible:no-oracle:not yet supported"
        );
        assert_eq!(
            label(judge_negative("runtime", "TypeError", &o)),
            "incompatible:negative-unsupported"
        );
        // the internal-error line under any other status is not one
        let wrong_code = out(3, PANIC);
        assert!(internal_error_line(&wrong_code).is_none());
    }

    #[test]
    fn internal_error_kinds_are_recognized() {
        for k in [
            "internal-error",
            "no-oracle:internal-error",
            "negative-internal-error",
        ] {
            assert!(is_internal_error_kind(k));
        }
        assert!(!is_internal_error_kind("exit 3"));
    }
}

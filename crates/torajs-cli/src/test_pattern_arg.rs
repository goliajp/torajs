//! `--test-name-pattern` / `--test-skip-pattern` and `--test-reporter`,
//! which `tr test` takes as Node does (`--flag=<value>` or
//! `--flag <value>`, once per pattern) and hands each test file's
//! `tr build` in the second spelling.

use std::process::ExitCode;
use torajs_core::modules::test_patterns::{PatternKind, Reporter, TestPatterns};

pub(crate) const REPORTER_FLAG: &str = "--test-reporter";

pub(crate) const FLAGS: [(&str, PatternKind); 2] = [
    ("--test-name-pattern", PatternKind::Name),
    ("--test-skip-pattern", PatternKind::Skip),
];

/// Adds the pattern the flag at `args[*i]` gives to `into`, with `*i`
/// moved past what was read, and returns the flag and its value as
/// given; `None` (and `*i` untouched) when `args[*i]` is not one of
/// the flags. `Err` is the message for a missing or invalid pattern.
pub(crate) fn take_test_pattern<'a>(
    args: &'a [String],
    i: &mut usize,
    into: &mut TestPatterns,
) -> Option<Result<(&'static str, &'a str), String>> {
    let arg = args.get(*i)?.as_str();
    let spelled = |flag: &'static str| {
        if arg == flag {
            Some(None)
        } else {
            Some(Some(arg.strip_prefix(flag)?.strip_prefix('=')?))
        }
    };
    let (flag, kind, value) = (FLAGS.iter().map(|&(f, k)| (f, Some(k))))
        .chain([(REPORTER_FLAG, None)])
        .find_map(|(flag, kind)| Some((flag, kind, spelled(flag)?)))?;
    let value = match value {
        Some(v) => v,
        None => {
            *i += 1;
            match args.get(*i) {
                Some(v) => v.as_str(),
                None => {
                    *i += 1;
                    let what = if kind.is_some() {
                        "a pattern"
                    } else {
                        "a reporter"
                    };
                    return Some(Err(format!("`{flag}` requires {what}")));
                }
            }
        }
    };
    *i += 1;
    let Some(kind) = kind else {
        return Some(match Reporter::named(value) {
            Some(r) => {
                into.reporter = r;
                Ok((flag, value))
            }
            None => Err(format!(
                "the reporter '{value}' is not one tr provides: spec, tap or dot"
            )),
        });
    };
    Some(match into.add(kind, value) {
        Ok(()) => Ok((flag, value)),
        Err(_) => Err(format!(
            "the argument '{flag}' is an invalid regular expression. Received '{value}'"
        )),
    })
}

/// For `tr build`, which takes the flags from `tr test` (they are not
/// in its help): whether `args[*i]` was one, and `Err` with the exit
/// code once it printed why its pattern was refused.
pub(crate) fn take_for_build(
    args: &[String],
    i: &mut usize,
    into: &mut TestPatterns,
) -> Result<bool, ExitCode> {
    match take_test_pattern(args, i, into) {
        None => Ok(false),
        Some(Ok(_)) => Ok(true),
        Some(Err(e)) => {
            eprintln!("error: {e}");
            Err(ExitCode::from(2))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn both_spellings_and_their_end_positions() {
        let a = args(&[
            "--test-name-pattern=a",
            "--test-skip-pattern",
            "/b/i",
            "x.ts",
        ]);
        let mut p = TestPatterns::default();
        let mut i = 0;
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(got, Some(Ok(("--test-name-pattern", "a"))));
        assert_eq!(i, 1);
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(got, Some(Ok(("--test-skip-pattern", "/b/i"))));
        assert_eq!(i, 3);
        assert_eq!(take_test_pattern(&a, &mut i, &mut p), None);
        assert_eq!(i, 3);
        assert!(!p.is_empty());
    }

    #[test]
    fn a_missing_or_invalid_pattern_is_an_error() {
        let mut p = TestPatterns::default();
        let a = args(&["--test-name-pattern"]);
        let mut i = 0;
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(
            got,
            Some(Err("`--test-name-pattern` requires a pattern".into()))
        );
        let a = args(&["--test-skip-pattern=("]);
        let mut i = 0;
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(
            got,
            Some(Err(
                "the argument '--test-skip-pattern' is an invalid regular \
                      expression. Received '('"
                    .into()
            ))
        );
        assert!(p.is_empty());
    }

    #[test]
    fn a_reporter_is_one_tr_provides() {
        let a = args(&[
            "--test-reporter=tap",
            "--test-reporter",
            "dot",
            "--test-reporter=junit",
        ]);
        let mut p = TestPatterns::default();
        let mut i = 0;
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(got, Some(Ok(("--test-reporter", "tap"))));
        assert_eq!(p.reporter, Reporter::Tap);
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(got, Some(Ok(("--test-reporter", "dot"))));
        assert_eq!((p.reporter, i), (Reporter::Dot, 3));
        let got = take_test_pattern(&a, &mut i, &mut p);
        assert_eq!(
            got,
            Some(Err(
                "the reporter 'junit' is not one tr provides: spec, tap or dot".into()
            ))
        );
        assert!(p.is_empty());
        // the destination is `tr test`'s own
        let a = args(&["--test-reporter-destination=stdout"]);
        assert_eq!(take_test_pattern(&a, &mut 0, &mut p), None);
    }
}

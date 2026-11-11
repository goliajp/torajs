//! `tr test --test-reporter=tap|dot` over a directory of two test files
//! and a module they import: the output is that of
//! `node --test --stack-trace-limit=0` with the same reporter on the same
//! files (Node v27.0.0-alpha.0.0.0), durations aside, without the
//! `location` line `tap` writes for a failed test.

use std::path::{Path, PathBuf};
use std::process::Command;

const HELPER: &str = "export function double(n: number): number {\n  return n * 2;\n}\n\
                      console.log(\"helper loaded\");\n";

const MATH: &str = "import { test } from \"node:test\";\nimport assert from \"node:assert\";\n\
                    import { double } from \"./lib/helper.ts\";\n\n\
                    test(\"doubles\", () => {\n  assert.strictEqual(double(2), 4);\n});\n\
                    test(\"doubles wrong\", () => {\n  assert.strictEqual(double(2), 5);\n});\n";

const STR: &str = "import { describe, it } from \"node:test\";\n\n\
                   describe(\"strings\", () => {\n  it(\"upper\", () => {\n    \
                   if (\"a\".toUpperCase() !== \"A\") throw new Error(\"upper\");\n  });\n  \
                   it.todo(\"lower\");\n});\n";

const TAP: &str = "TAP version 13
# Subtest: strings
    # Subtest: upper
    ok 1 - upper
      ---
      duration_ms: *
      type: 'test'
      ...
    # Subtest: lower
    ok 2 - lower # TODO
      ---
      duration_ms: *
      type: 'test'
      ...
    1..2
ok 1 - strings
  ---
  duration_ms: *
  type: 'suite'
  ...
# helper loaded
# Subtest: doubles
ok 2 - doubles
  ---
  duration_ms: *
  type: 'test'
  ...
# Subtest: doubles wrong
not ok 3 - doubles wrong
  ---
  duration_ms: *
  type: 'test'
  failureType: 'testCodeFailure'
  error: |-
    Expected values to be strictly equal:
\u{20}\u{20}\u{20}\u{20}
    4 !== 5
\u{20}\u{20}\u{20}\u{20}
  code: 'ERR_ASSERTION'
  name: 'AssertionError'
  expected: 5
  actual: 4
  operator: 'strictEqual'
  ...
1..3
# tests 4
# suites 1
# pass 2
# fail 1
# cancelled 0
# skipped 0
# todo 1
# duration_ms *
";

const DOT: &str = "....X

Failed tests:

\u{2716} doubles wrong
  [AssertionError [ERR_ASSERTION]: Expected values to be strictly equal:
\u{20}\u{20}
  4 !== 5
  ] {
    generatedMessage: true,
    code: 'ERR_ASSERTION',
    actual: 4,
    expected: 5,
    operator: 'strictEqual',
    diff: 'simple'
  }
";

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-test-reporters-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    for (name, src) in [
        ("lib/helper.ts", HELPER),
        ("math.test.ts", MATH),
        ("lib/str.test.ts", STR),
    ] {
        std::fs::write(dir.join(name), src).unwrap();
    }
    dir
}

/// Without the durations both reporters print: ` (<number>ms)`, and the
/// number of a `duration_ms` line or YAML entry as `*`.
fn without_durations(out: &str) -> String {
    let mut s = String::new();
    for line in out.split_inclusive('\n') {
        let key = ["# duration_ms ", "duration_ms: "]
            .iter()
            .find_map(|k| line.find(k).map(|at| &line[..at + k.len()]));
        if let Some(head) = key {
            s.push_str(head);
            s.push_str("*\n");
            continue;
        }
        match (line.find(" ("), line.find("ms)")) {
            (Some(open), Some(close)) if open < close => {
                s.push_str(&line[..open]);
                s.push_str(&line[close + 3..]);
            }
            _ => s.push_str(line),
        }
    }
    s
}

fn tr_test(dir: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let o = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("test")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code(),
    )
}

#[test]
fn tap_reports_as_node_does() {
    let dir = project("tap");
    for args in [&["--test-reporter=tap"][..], &["--test-reporter", "tap"]] {
        let (out, err, code) = tr_test(&dir, args);
        assert_eq!(err, "");
        assert_eq!(without_durations(&out), TAP);
        assert_eq!(code, Some(1));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn dot_reports_as_node_does() {
    let dir = project("dot");
    let (out, err, code) = tr_test(&dir, &["--test-reporter=dot"]);
    assert_eq!(err, "");
    assert_eq!(without_durations(&out), DOT);
    assert_eq!(code, Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_report_goes_to_its_destination() {
    let dir = project("dest");
    let args = [
        "--test-reporter=tap",
        "--test-reporter-destination=report.tap",
    ];
    let (out, err, code) = tr_test(&dir, &args);
    assert_eq!((out.as_str(), err.as_str(), code), ("", "", Some(1)));
    let file = std::fs::read_to_string(dir.join("report.tap")).unwrap();
    assert_eq!(without_durations(&file), TAP);
    let args = [
        "--test-reporter=dot",
        "--test-reporter-destination",
        "stderr",
    ];
    let (out, err, _) = tr_test(&dir, &args);
    assert_eq!(out, "");
    assert_eq!(without_durations(&err), DOT);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reporter_flags_tr_does_not_take_stop_it_before_any_file_runs() {
    let dir = project("bad");
    let cases: [(&[&str], &str); 3] = [
        (
            &["--test-reporter=junit"],
            "error: the reporter 'junit' is not one tr provides: spec, tap or dot\n",
        ),
        (
            &["--test-reporter=tap", "--test-reporter=dot"],
            "error: tr test takes one --test-reporter\n",
        ),
        (
            &["--test-reporter-destination=stdout"],
            "error: The argument '--test-reporter' must match the number of specified \
             '--test-reporter-destination'. Received []\n",
        ),
    ];
    for (args, want) in cases {
        let (out, err, code) = tr_test(&dir, args);
        assert_eq!(
            (out.as_str(), err.as_str(), code),
            ("", want, Some(2)),
            "{args:?}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

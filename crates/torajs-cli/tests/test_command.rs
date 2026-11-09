//! `tr test` over a directory of two test files and a module they
//! import: the output is `node --test --stack-trace-limit=0`'s on the
//! same files, durations aside, without its `test at` line for a test
//! (node prints one for a file that failed as a whole, and so does tr).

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

const EXPECTED: &str = "\u{25B6} strings
  \u{2714} upper
  \u{2714} lower # TODO
\u{2714} strings
helper loaded
\u{2714} doubles
\u{2716} doubles wrong
\u{2139} tests 4
\u{2139} suites 1
\u{2139} pass 2
\u{2139} fail 1
\u{2139} cancelled 0
\u{2139} skipped 0
\u{2139} todo 1
\u{2139} duration_ms *

\u{2716} failing tests:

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
    let dir = std::env::temp_dir().join(format!("tr-test-command-{tag}-{}", std::process::id()));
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

/// Without its ` (<number>ms)` durations, and the `duration_ms` line's
/// number as `*`.
fn without_durations(out: &str) -> String {
    let mut s = String::new();
    for line in out.split_inclusive('\n') {
        if line.starts_with("\u{2139} duration_ms ") {
            s.push_str("\u{2139} duration_ms *\n");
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

fn tr_test(dir: &Path, args: &[&str]) -> (String, Option<i32>) {
    let o = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("test")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(err, "", "stderr");
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        o.status.code(),
    )
}

#[test]
fn a_directory_s_test_files_run_in_node_s_order_and_add_up() {
    let dir = project("dir");
    let (out, code) = tr_test(&dir, &[]);
    assert_eq!(without_durations(&out), EXPECTED);
    assert_eq!(code, Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

// exits with status 3 once its run is over; node's output below is for
// the same file exiting from a timer set by the test, and node would
// finish this long microtask chain before it starts the tests
const EXITS: &str = "import { test } from \"node:test\";\n\n\
                     test(\"passes\", () => {});\n\
                     let ticks = 0;\n\
                     const tick = (): void => {\n  \
                     if (++ticks < 10000) Promise.resolve().then(tick);\n  \
                     else process.exit(3);\n};\n\
                     tick();\n";

const EXITS_EXPECTED: &str = "\u{2714} passes
\u{2716} exits.test.ts
\u{2139} tests 2
\u{2139} suites 0
\u{2139} pass 1
\u{2139} fail 1
\u{2139} cancelled 0
\u{2139} skipped 0
\u{2139} todo 0
\u{2139} duration_ms *

\u{2716} failing tests:

test at exits.test.ts:1:1
\u{2716} exits.test.ts
  'test failed'
";

#[test]
fn a_file_exiting_with_a_failure_after_its_tests_passed_fails() {
    let dir = std::env::temp_dir().join(format!("tr-test-command-exits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("exits.test.ts"), EXITS).unwrap();
    let (out, code) = tr_test(&dir, &[]);
    assert_eq!(without_durations(&out), EXITS_EXPECTED);
    assert_eq!(code, Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_named_directly_runs_alone() {
    let dir = project("file");
    let (out, code) = tr_test(&dir, &["lib/str.test.ts"]);
    let out = without_durations(&out);
    assert!(
        out.starts_with("\u{25B6} strings\n  \u{2714} upper\n"),
        "{out}"
    );
    assert!(
        out.contains("\u{2139} tests 2\n\u{2139} suites 1\n"),
        "{out}"
    );
    assert!(!out.contains("helper loaded"), "{out}");
    assert_eq!(code, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

const ONLY: &str = "import { describe, it, test } from \"node:test\";\n\n\
                    test(\"plain\", () => {});\n\
                    test.only(\"marked\", () => {});\n\
                    describe(\"outer\", () => {\n  \
                    it(\"left\", () => {});\n  \
                    it(\"kept\", { only: true }, () => {});\n});\n";

const ONLY_NOTE: &str =
    "\u{2139} 'only' and 'runOnly' require the --test-only command-line option.";

fn only_counts(tests: u32, pass: u32) -> String {
    format!(
        "\u{2139} tests {tests}\n\u{2139} suites 1\n\u{2139} pass {pass}\n\u{2139} fail 0\n\
         \u{2139} cancelled 0\n\u{2139} skipped 0\n\u{2139} todo 0\n\u{2139} duration_ms *\n"
    )
}

#[test]
fn only_needs_the_flag_under_tr_test() {
    let dir = std::env::temp_dir().join(format!("tr-test-command-only-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("only.test.ts"), ONLY).unwrap();
    let (out, code) = tr_test(&dir, &[]);
    let all = format!(
        "\u{2714} plain\n\u{2714} marked\n{ONLY_NOTE}\n\u{25B6} outer\n  \u{2714} left\n  \
         \u{2714} kept\n  {ONLY_NOTE}\n\u{2714} outer\n{}",
        only_counts(4, 4)
    );
    assert_eq!(without_durations(&out), all);
    assert_eq!(code, Some(0));
    let (out, code) = tr_test(&dir, &["--test-only"]);
    let only = format!(
        "\u{2714} marked\n\u{25B6} outer\n  \u{2714} kept\n\u{2714} outer\n{}",
        only_counts(2, 2)
    );
    assert_eq!(without_durations(&out), only);
    assert_eq!(code, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

const UNMARKED: &str = "import { describe, it, test } from \"node:test\";\n\n\
                        test(\"plain\", () => {});\n\
                        describe(\"outer\", () => {\n  it(\"left\", () => {});\n});\n";

// a file whose tests all are left out counts as one test, as one that
// declares none does
#[test]
fn test_only_runs_no_unmarked_test_even_when_none_is_marked() {
    let dir = std::env::temp_dir().join(format!("tr-test-command-unmarked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("unmarked.test.ts"), UNMARKED).unwrap();
    let (out, code) = tr_test(&dir, &["--test-only"]);
    let none = "\u{2714} unmarked.test.ts\n\u{2139} tests 1\n\u{2139} suites 0\n\
                \u{2139} pass 1\n\u{2139} fail 0\n\u{2139} cancelled 0\n\u{2139} skipped 0\n\
                \u{2139} todo 0\n\u{2139} duration_ms *\n";
    assert_eq!(without_durations(&out), none);
    assert_eq!(code, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

const PATTERNS: &str = "import { describe, it, test } from \"node:test\";\n\n\
                        describe(\"math\", () => {\n  console.log(\"math body\");\n  \
                        it(\"adds\", () => {});\n  it(\"Subtracts\", () => {});\n  \
                        describe(\"deep\", () => {\n    console.log(\"deep body\");\n    \
                        it(\"mul\", () => {});\n  });\n});\n\
                        describe(\"str\", () => {\n  console.log(\"str body\");\n  \
                        it(\"upper\", () => {});\n});\n\
                        test(\"outer\", async (t) => {\n  console.log(\"outer body\");\n  \
                        await t.test(\"inner\", () => {});\n});\n\
                        test(\"adds too\", () => {});\n";

const BODIES: &str = "math body\ndeep body\nstr body\n";

fn pattern_counts(tests: u32, suites: u32) -> String {
    format!(
        "\u{2139} tests {tests}\n\u{2139} suites {suites}\n\u{2139} pass {tests}\n\
         \u{2139} fail 0\n\u{2139} cancelled 0\n\u{2139} skipped 0\n\u{2139} todo 0\n\
         \u{2139} duration_ms *\n"
    )
}

// each expected output is `node --test` 27.0.0-alpha's on the same file
// with the same flags, durations aside; suite bodies run whatever the
// patterns, the bodies of tests they leave out do not
#[test]
fn name_and_skip_patterns_pick_the_tests_as_node_does() {
    let dir = std::env::temp_dir().join(format!("tr-test-command-patterns-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.test.ts"), PATTERNS).unwrap();
    let cases: [(&[&str], String); 5] = [
        // a test's own name
        (
            &["--test-name-pattern=adds"],
            format!(
                "{BODIES}\u{25B6} math\n  \u{2714} adds\n\u{2714} math\n\u{2714} adds too\n{}",
                pattern_counts(2, 1)
            ),
        ),
        // an ancestor's name
        (
            &["--test-name-pattern", "math"],
            format!(
                "{BODIES}\u{25B6} math\n  \u{2714} adds\n  \u{2714} Subtracts\n  \u{25B6} deep\n    \
                 \u{2714} mul\n  \u{2714} deep\n\u{2714} math\n{}",
                pattern_counts(3, 2)
            ),
        ),
        // the ancestors' names and its own joined, a pattern with
        // flags, and two patterns either of which picks a test
        (
            &[
                "--test-name-pattern=math deep",
                "--test-name-pattern=/subtracts/i",
            ],
            format!(
                "{BODIES}\u{25B6} math\n  \u{2714} Subtracts\n  \u{25B6} deep\n    \
                 \u{2714} mul\n  \u{2714} deep\n\u{2714} math\n{}",
                pattern_counts(2, 2)
            ),
        ),
        // a skipped suite takes its tests with it
        (
            &[
                "--test-skip-pattern=math",
                "--test-skip-pattern",
                "/^adds$/",
            ],
            format!(
                "{BODIES}outer body\n\u{25B6} str\n  \u{2714} upper\n\u{2714} str\n\u{25B6} outer\n  \
                 \u{2714} inner\n\u{2714} outer\n\u{2714} adds too\n{}",
                pattern_counts(4, 1)
            ),
        ),
        // a file none of whose tests is picked is one test, which passes
        (
            &["--test-name-pattern=inner"],
            format!("{BODIES}\u{2714} p.test.ts\n{}", pattern_counts(1, 0)),
        ),
    ];
    for (args, expected) in cases {
        let (out, code) = tr_test(&dir, args);
        assert_eq!(without_durations(&out), expected, "{args:?}");
        assert_eq!(code, Some(0), "{args:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

const HOOKED: &str = "import { after, before, describe, it, test } from \"node:test\";\n\n\
                      describe(\"s1\", () => {\n  before(() => console.log(\"s1 before\"));\n  \
                      after(() => console.log(\"s1 after\"));\n  it(\"keep\", () => {});\n  \
                      it(\"drop\", () => {});\n});\n\
                      describe(\"s2\", () => {\n  before(() => console.log(\"s2 before\"));\n  \
                      after(() => console.log(\"s2 after\"));\n  it(\"drop2\", () => {});\n});\n\
                      test(\"t\", async (t) => {\n  console.log(\"t body\");\n  \
                      await t.test(\"tsub\", () => console.log(\"tsub body\"));\n  \
                      await t.test(\"keep sub\", () => console.log(\"keep sub body\"));\n});\n";

// as above, `node --test`'s output: a suite the patterns leave out runs
// no `before` or `after` hook, a skip pattern reaches a subtest a
// test's function declares, and a suite whose only match the skip
// patterns take is left out whole
#[test]
fn patterns_leave_out_hooks_subtests_and_emptied_suites() {
    let dir = std::env::temp_dir().join(format!("tr-test-command-hooked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("h.test.ts"), HOOKED).unwrap();
    let cases: [(&[&str], String); 3] = [
        (
            &["--test-name-pattern=keep"],
            format!(
                "s1 before\ns1 after\n\u{25B6} s1\n  \u{2714} keep\n\u{2714} s1\n{}",
                pattern_counts(1, 1)
            ),
        ),
        (
            &["--test-skip-pattern=tsub"],
            format!(
                "s1 before\ns1 after\ns2 before\ns2 after\nt body\nkeep sub body\n\
                 \u{25B6} s1\n  \u{2714} keep\n  \u{2714} drop\n\u{2714} s1\n\
                 \u{25B6} s2\n  \u{2714} drop2\n\u{2714} s2\n\
                 \u{25B6} t\n  \u{2714} keep sub\n\u{2714} t\n{}",
                pattern_counts(5, 2)
            ),
        ),
        (
            &["--test-name-pattern=keep", "--test-skip-pattern=/^keep$/"],
            format!("\u{2714} h.test.ts\n{}", pattern_counts(1, 0)),
        ),
    ];
    for (args, expected) in cases {
        let (out, code) = tr_test(&dir, args);
        assert_eq!(without_durations(&out), expected, "{args:?}");
        assert_eq!(code, Some(0), "{args:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// skip patterns alone leave a suite whose tests they all skip in place
#[test]
fn a_suite_whose_tests_are_all_skipped_still_reports() {
    let dir = std::env::temp_dir().join(format!("tr-test-command-emptied-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.test.ts"), PATTERNS).unwrap();
    let (out, code) = tr_test(
        &dir,
        &["--test-skip-pattern=/^(adds|Subtracts|mul|upper|outer)$/"],
    );
    let expected = format!(
        "{BODIES}\u{25B6} math\n  \u{2714} deep\n\u{2714} math\n\u{2714} str\n\u{2714} adds too\n{}",
        pattern_counts(1, 3)
    );
    assert_eq!(without_durations(&out), expected);
    assert_eq!(code, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_invalid_pattern_stops_tr_test_before_any_file_runs() {
    let o = Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["test", "--test-name-pattern", "(", "no-such-dir"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        "error: the argument '--test-name-pattern' is an invalid regular expression. \
         Received '('\n"
    );
    assert_eq!(o.stdout, b"");
}

use super::*;

fn run(stdout: &str, ok: bool) -> FileRun {
    FileRun {
        stdout: stdout.to_string(),
        ok,
        code: Some(if ok { 0 } else { 1 }),
        signal: None,
        ms: 2.5,
    }
}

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
    let mut t = Report::new(Reporter::Spec);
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
    let mut t = Report::new(Reporter::Spec);
    assert_eq!(
        t.add(Path::new("./a.test.ts"), run("hi\n", true)),
        "hi\n\u{2714} a.test.ts (2.5ms)\n"
    );
    assert_eq!(
        t.add(Path::new("b.test.ts"), run("hi\n", false)),
        "hi\n\u{2716} b.test.ts (2.5ms)\n"
    );
    assert_eq!(t.counts, [2, 0, 1, 1, 0, 0, 0]);
    assert_eq!(
        t.failures,
        ["test at b.test.ts:1:1\n\u{2716} b.test.ts (2.5ms)\n  'test failed'\n"]
    );
}

const TAP_FILE: &str = "log # one\n\n\u{1}torajs-tap\n# Subtest: a\nok 1 - a\n  ---\n  \
                        duration_ms: 1\n  type: 'test'\n  ...\n# Subtest: s\n    # Subtest: b\n    \
                        ok 1 - b\n      ---\n      duration_ms: 1\n      type: 'test'\n      ...\n    \
                        1..1\nok 2 - s\n  ---\n  duration_ms: 1\n  type: 'suite'\n  ...\n\
                        \u{1}torajs-test 2 1 2 0 0 0 0\n";

#[test]
fn tap_numbers_the_top_level_tests_across_files() {
    let mut t = Report::new(Reporter::Tap);
    assert_eq!(t.head(), "TAP version 13\n");
    let first = t.add(Path::new("a.test.ts"), run(TAP_FILE, true));
    assert!(
        first.starts_with("# log \\# one\n# Subtest: a\nok 1 - a\n"),
        "{first}"
    );
    let second = t.add(Path::new("b.test.ts"), run(TAP_FILE, true));
    assert!(second.contains("\nok 3 - a\n"), "{second}");
    assert!(second.contains("\n    ok 1 - b\n"), "{second}");
    assert!(second.contains("\nok 4 - s\n"), "{second}");
    // a file that is one test as a whole is numbered by its place among
    // the files, and counts toward the plan
    let whole = t.add(Path::new("c.test.ts"), run("", false));
    assert_eq!(
        whole,
        "# Subtest: c.test.ts\nnot ok 3 - c.test.ts\n  ---\n  duration_ms: 2.5\n  type: 'test'\n  \
         failureType: 'testCodeFailure'\n  exitCode: 1\n  signal: ~\n  error: 'test failed'\n  \
         code: 'ERR_TEST_FAILURE'\n  ...\n"
    );
    assert_eq!(
        t.summary(9.0),
        "1..5\n# tests 5\n# suites 2\n# pass 4\n# fail 1\n# cancelled 0\n# skipped 0\n\
         # todo 0\n# duration_ms 9\n"
    );
}

#[test]
fn dot_lays_out_every_file_s_marks_twenty_to_a_line() {
    let mut t = Report::new(Reporter::Dot);
    let file = "out\n\u{1}torajs-dot ..X.......X\n\u{1}torajs-test 11 0 9 2 0 0 0\n\
                \u{1}torajs-test-failure\n\u{2716} f (1ms)\n  [Error: x]\n";
    assert_eq!(t.add(Path::new("a.test.ts"), run(file, false)), "");
    assert_eq!(t.add(Path::new("b.test.ts"), run(file, false)), "");
    assert_eq!(t.add(Path::new("c.test.ts"), run("", true)), "");
    let failure = "\u{2716} f (1ms)\n  [Error: x]\n";
    assert_eq!(
        t.summary(1.0),
        format!("..X.......X..X......\n.X.\n\nFailed tests:\n\n{failure}{failure}")
    );
    assert!(t.failed());
}

#[test]
fn tap_escapes_as_node_does() {
    assert_eq!(tap_escape("a\nb#c\\d\te"), "a\\\\nb\\#c\\\\d\\\\te");
    assert_eq!(signal_name(11), "SIGSEGV");
}

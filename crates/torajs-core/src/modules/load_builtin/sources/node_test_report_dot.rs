//! Node's `dot` reporter, which a build given `--test-reporter=dot`
//! links in place of the `spec` one ([`super::node_test_report`]): a
//! `.` for each test or suite that passed and an `X` for each that
//! failed, twenty to a line (the width Node takes when stdout is not a
//! terminal), then every failure as the `spec` reporter titles it.
//! Under `tr test` the marks, the counts and the failures go to
//! `tr test`, which lays out every file's marks together.

/// The pieces of the module with this reporter, in order.
pub(super) const SOURCE: [&str; 4] = [
    super::node_test_report::NODE_SRC,
    super::node_test_report::TITLE_SRC,
    super::node_test_report::COUNT_SRC,
    SRC,
];

const SRC: &str = r#"// the marks of the tests reported so far, and their failures
let __dot_marks = "";
const __dot_failures: string[] = [];

export function reportStart(t: TestNode): void {}

export function reportEnd(t: TestNode): void {
  __dot_marks += t.passed ? "." : "X";
  __count(t);
  if (t.passed) return;
  // what failed it: the value thrown, unwrapped from the runner's
  // ERR_TEST_FAILURE, or the count of its subtests that failed
  let error: any = t.error;
  if (!t.threw) {
    let failed = 0;
    for (const c of t.children) if (!c.passed && c.todo === undefined) failed++;
    error = failed + (failed > 1 ? " subtests failed" : " subtest failed");
  } else if (error instanceof Error && (error as any).code === "ERR_TEST_FAILURE") error = (error as any).cause;
  const text = __inspect(error, { colors: false, breakLength: Infinity });
  __dot_failures.push(__title(t) + "\n  " + text.split(/\r?\n/).join("\n  ") + "\n");
}

// what the run prints once it is over
export function reportSummary(durationMs: number): string {
  if (process.env.TORAJS_TEST_CONTEXT === "child") {
    let out = "\u0001torajs-dot " + __dot_marks + "\n\u0001torajs-test " +
      [counts.tests, counts.suites, counts.pass, counts.fail, counts.cancelled, counts.skipped, counts.todo].join(" ") + "\n";
    for (const f of __dot_failures) out += "\u0001torajs-test-failure\n" + f;
    return out;
  }
  let out = "";
  for (let i = 0; i < __dot_marks.length; i += 20) {
    const line = __dot_marks.slice(i, i + 20);
    out += line.length === 20 ? line + "\n" : line;
  }
  out += "\n";
  if (__dot_failures.length > 0) out += "\nFailed tests:\n\n" + __dot_failures.join("");
  return out;
}
"#;

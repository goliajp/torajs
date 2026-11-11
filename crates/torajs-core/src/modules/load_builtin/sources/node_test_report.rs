//! The source of the `internal/test_runner/reporter` module, which only
//! the `test` module imports: Node's `spec` reporter. It
//! hears a test start and finish and keeps the lines it would print;
//! the run prints them once every test has finished, as Node's
//! reporter stream reaches stdout only after the tests' own output when
//! nothing waits on a timer. A failed test's location is not known, so
//! the failure list has no `test at file:line:column` line, as Node's
//! has none for a test without one.
//! Under `tr test` (`TORAJS_TEST_CONTEXT=child`) the counts and the
//! failure list go to `tr test` instead, which adds up every file's.

/// The pieces of the module with the `spec` reporter, in order.
pub(super) const SPEC: [&str; 5] = [
    NODE_SRC,
    TITLE_SRC,
    SPEC_END_SRC,
    COUNT_SRC,
    SPEC_SUMMARY_SRC,
];

/// The test tree's node, which every reporter reads.
pub(super) const NODE_SRC: &str = r#"import { inspectWith as __inspect } from "node:internal/util/inspect";

// one test or suite: its place in the tree and, once it ran, its outcome
export class TestNode {
  name: string;
  body: any;
  suite: boolean;
  skip: any;
  todo: any;
  // declared with `only`, and whether a test under it was
  only: boolean = false;
  hasOnly: boolean = false;
  // the lines printed under the test's own: `only`'s note, diagnostics
  note: any = undefined;
  nesting: number;
  parent: any;
  children: any[] = [];
  before: any[] = [];
  after: any[] = [];
  beforeEach: any[] = [];
  // its own `afterEach` hooks come first, before the ones it takes on
  afterEach: any[] = [];
  ownAfterEach: number = 0;
  passed: boolean = true;
  // the value the test threw, kept apart from a suite failing because
  // a test in it did
  error: any = undefined;
  threw: boolean = false;
  // its parent's body threw before it could run
  cancelled: boolean = false;
  // a suite's body threw or rejected: its tests are cancelled
  broken: boolean = false;
  // a suite's body returned a promise, or waits behind one: settles once
  // the body has declared everything it will
  built: any = undefined;
  buildEnd: any = undefined;
  // a microtask has run since the suite's body started
  resumed: boolean = false;
  // a test's subtests waiting to run, whether one is running and, while
  // the test waits for them, what it calls once none is
  queue: any[] = [];
  draining: boolean = false;
  drained: any = undefined;
  // reported, and whether its parent failed before it could finish
  finished: boolean = false;
  // the tracker behind its context's `mock`, once used
  mocks: any = undefined;
  // the promise its function returned is pending
  inBody: boolean = false;
  doomed: boolean = false;
  duration: number = 0;
  done: any;
  settle: any = undefined;
  constructor(name: string, fn: any, suite: boolean, skip: any, todo: any, parent: any) {
    this.name = name;
    this.body = fn;
    this.suite = suite;
    this.skip = skip;
    this.todo = todo;
    this.parent = parent;
    this.nesting = parent === null ? -1 : parent.nesting + 1;
    this.done = new Promise((resolve) => {
      this.settle = resolve;
    });
  }
}

"#;

/// What the reporters keep and how they title a finished test.
pub(super) const TITLE_SRC: &str = r#"// the tests started and not yet reported, newest first, and the
// suites whose `▶` line is already out
const __started: any[] = [];
const __opened: any[] = [];
const __lines: string[] = [];
const __failures: string[] = [];
export const counts = { tests: 0, suites: 0, pass: 0, fail: 0, cancelled: 0, skipped: 0, todo: 0 };

function __indent(nesting: number): string {
  return "  ".repeat(nesting);
}

function __mark(text: any, fallback: string): string {
  return typeof text === "string" && text.length > 0 ? text : fallback;
}

// a finished test's line, without its indent
function __title(t: TestNode): string {
  let symbol = t.passed ? "✔ " : "✖ ";
  let title = t.name;
  if (t.duration) title += " (" + t.duration + "ms)";
  if (t.skip !== undefined) {
    title += " # " + __mark(t.skip, "SKIP");
    symbol = "﹣ ";
  } else if (t.todo !== undefined) {
    title += " # " + __mark(t.todo, "TODO");
    if (!t.passed) symbol = "⚠ ";
  }
  return symbol + title;
}

"#;

/// The `spec` reporter hearing a test start and end.
pub(super) const SPEC_END_SRC: &str = r#"export function reportStart(t: TestNode): void {
  __started.unshift(t);
}

export function reportEnd(t: TestNode): void {
  __started.shift();
  let prefix = "";
  while (__started.length > 0) {
    const parent = __started.pop();
    __opened.unshift(parent);
    prefix += __indent(parent.nesting) + "▶ " + parent.name + "\n";
  }
  if (__opened.length > 0 && __opened[0] === t) __opened.shift();
  __lines.push(prefix + __indent(t.nesting) + __title(t) + "\n");
  if (t.note !== undefined) __lines.push(__indent(t.nesting) + "ℹ " + t.note + "\n");
  __count(t);
  if (t.threw) {
    const text = __inspect(t.error, { colors: false, breakLength: Infinity });
    __failures.push(__title(t) + "\n  " + text.split(/\r?\n/).join("\n  ") + "\n");
  }
}

"#;

/// How a finished test adds to the counts.
pub(super) const COUNT_SRC: &str = r#"function __count(t: TestNode): void {
  if (t.suite) {
    counts.suites++;
    return;
  }
  if (t.skip !== undefined) counts.skipped++;
  else if (t.todo !== undefined) counts.todo++;
  else if (t.cancelled) counts.cancelled++;
  else if (!t.passed) counts.fail++;
  else counts.pass++;
  counts.tests++;
}

"#;

/// What the `spec` reporter prints once the run is over.
pub(super) const SPEC_SUMMARY_SRC: &str = r#"// what the run prints once it is over
export function reportSummary(durationMs: number): string {
  let out = __lines.join("");
  if (process.env.TORAJS_TEST_CONTEXT === "child") {
    out += "\u0001torajs-test " + [counts.tests, counts.suites, counts.pass, counts.fail, counts.cancelled, counts.skipped, counts.todo].join(" ") + "\n";
    for (const f of __failures) out += "\u0001torajs-test-failure\n" + f;
    return out;
  }
  out += "ℹ tests " + counts.tests + "\n";
  out += "ℹ suites " + counts.suites + "\n";
  out += "ℹ pass " + counts.pass + "\n";
  out += "ℹ fail " + counts.fail + "\n";
  out += "ℹ cancelled " + counts.cancelled + "\n";
  out += "ℹ skipped " + counts.skipped + "\n";
  out += "ℹ todo " + counts.todo + "\n";
  out += "ℹ duration_ms " + durationMs + "\n";
  if (__failures.length > 0) out += ["\n✖ failing tests:\n", ...__failures].join("\n");
  return out;
}
"#;

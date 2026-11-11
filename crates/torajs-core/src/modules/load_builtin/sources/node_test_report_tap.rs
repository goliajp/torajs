//! Node's `tap` reporter, which a build given `--test-reporter=tap`
//! links in place of the `spec` one ([`super::node_test_report`]): TAP
//! version 13, a `# Subtest:` line as each test starts, its `ok` /
//! `not ok` line numbered among its parent's, the YAML block of its
//! duration, type and failure, and its diagnostics as `#` lines; a
//! test's subtests close with their plan line. A failed test's location
//! is not known, so its block has no `location` line, and an error's
//! stack has no frames to print. The `test` module, under this reporter,
//! keeps a test's diagnostics apart and marks a test a hook failed
//! ([`splice_test`]).
//! Under `tr test` the counts go to `tr test` behind the lines, which it
//! numbers across every file and closes with the plan and the counts.

/// The module's source with this reporter.
pub(super) fn source() -> String {
    let node = super::node_test_report::NODE_SRC.replacen(FIELD_AFTER, NODE_FIELDS, 1);
    [
        node.as_str(),
        super::node_test_report::TITLE_SRC,
        super::node_test_report::COUNT_SRC,
        SRC,
    ]
    .concat()
}

const FIELD_AFTER: &str = "  passed: boolean = true;\n";
const NODE_FIELDS: &str = "  passed: boolean = true;
  // a hook failed it, and the number of its subtests reported so far
  hookFailed: boolean = false;
  reported: number = 0;
";

/// The `test` module's source `src` as this reporter reads it: each of
/// [`TEST_EDITS`] made once.
pub(super) fn splice_test(src: String) -> String {
    let mut out = src;
    for (from, to) in TEST_EDITS {
        out = out.replacen(from, to, 1);
    }
    out
}

/// What the `test` module's source says, and what this reporter has it
/// say instead.
pub(super) const TEST_EDITS: [(&str, &str); 4] = [
    // each diagnostic is its own `#` line
    (
        "t.note = t.note.map((v: any) => `${v}`).join(\"\\n\" + \"  \".repeat(t.nesting) + \"ℹ \");",
        "t.note = t.note.map((v: any) => `${v}`);",
    ),
    (
        "    for (const h of t.parent.beforeEach) await __call(h, ctx);\n",
        "    for (const h of t.parent.beforeEach)
      try {
        await __call(h, ctx);
      } catch (e) {
        t.hookFailed = true;
        throw e;
      }
",
    ),
    (
        "      await __call(h, ctx);\n    } catch (e) {\n      if (!t.threw) __fail(t, e);\n",
        "      await __call(h, ctx);
    } catch (e) {
      if (!t.threw) {
        __fail(t, e);
        t.hookFailed = true;
      }
",
    ),
    (
        "    for (const h of s.before) await __call(h, undefined);\n  } catch (e) {\n    __fail(s, e);\n",
        "    for (const h of s.before) await __call(h, undefined);
  } catch (e) {
    __fail(s, e);
    s.hookFailed = true;
",
    ),
];

const SRC: &str = r##"const __TAP_INSPECT = { colors: false, breakLength: Infinity };
// the runner's own failures, which it keeps as these strings
const __TAP_CANCELLED = "test did not finish before its parent and was cancelled";
const __TAP_LATE = "test could not be started because its parent finished";
// the tests the root reported
let __tap_top = 0;

function __tap_escape(s: string): string {
  // in Node's order: a backslash an earlier escape wrote is doubled too
  return s
    .replaceAll("\b", "\\b")
    .replaceAll("\f", "\\f")
    .replaceAll("\t", "\\t")
    .replaceAll("\n", "\\n")
    .replaceAll("\r", "\\r")
    .replaceAll("\v", "\\v")
    .replaceAll("\\", "\\\\")
    .replaceAll("#", "\\#");
}

function __tap_indent(nesting: number): string {
  return "    ".repeat(nesting);
}

function __tap_directive(word: string, text: any): string {
  return " # " + word + (typeof text === "string" && text.length > 0 ? " " + __tap_escape(text) : "");
}

function __tap_assertion_like(v: any): boolean {
  return v !== null && typeof v === "object" && "expected" in v && "actual" in v;
}

// `value` as Node's tap reporter writes it in a YAML block, under `name`
// (a `null` name writes an object's entries in place)
function __tap_yaml(indent: string, name: any, value: any, seen: any): string {
  if (value === undefined) return "";
  const prefix = indent + "  " + name + ":";
  if (value === null) return prefix + " ~\n";
  if (typeof value !== "object") {
    if (typeof value !== "string") return prefix + " " + __inspect(value, __TAP_INSPECT) + "\n";
    const lines = value.split(/\n|\r\n/);
    if (lines.length === 1) return prefix + " " + __inspect(value, __TAP_INSPECT) + "\n";
    let text = prefix + " |-\n";
    for (const line of lines) text += indent + "    " + line + "\n";
    return text;
  }
  seen.add(value);
  const error = value instanceof Error;
  let inner = indent;
  let out = "";
  if (name !== null) {
    out += prefix;
    if (value instanceof Date) out += " " + value.toISOString();
    out += "\n";
    inner += "  ";
  }
  for (const [key, v] of Object.entries(value)) {
    if (error && (key === "cause" || key === "code")) continue;
    if (seen.has(v)) out += inner + "  " + key + ": <Circular>\n";
    else out += __tap_yaml(inner, key, v, seen);
  }
  if (error) out += __tap_error(indent, value, seen);
  return out;
}

// an error's own part of its block: what it says, unwrapped from the
// runner's ERR_TEST_FAILURE when the test's code or a hook threw it
function __tap_error(indent: string, e: any, seen: any): string {
  const cause = e.cause;
  let message = e.message ?? "<unknown error>";
  let name = e.name;
  let code = e.code;
  let expected = e.expected;
  let actual = e.actual;
  let operator = e.operator;
  let assertion = __tap_assertion_like(e);
  if (code === "ERR_TEST_FAILURE" && (e.failureType === "testCodeFailure" || e.failureType === "hookFailed")) {
    code = cause?.code ?? code;
    name = cause?.name ?? name;
    message = cause?.message ?? message;
    if (__tap_assertion_like(cause)) {
      expected = cause.expected;
      actual = cause.actual;
      operator = cause.operator ?? operator;
      assertion = true;
    }
  }
  let out = __tap_yaml(indent, "error", message, seen);
  if (code) out += __tap_yaml(indent, "code", code, seen);
  if (name && name !== "Error") out += __tap_yaml(indent, "name", name, seen);
  if (assertion) {
    out += __tap_yaml(indent, "expected", expected, new Set(seen));
    out += __tap_yaml(indent, "actual", actual, new Set(seen));
    if (operator) out += __tap_yaml(indent, "operator", operator, seen);
  }
  return out;
}

// why `t` failed, as Node names it
function __tap_failure_type(t: TestNode): string {
  if (t.cancelled) return "cancelledByParent";
  if (!t.threw) return "subtestsFailed";
  if (t.error === __TAP_LATE) return "parentAlreadyFinished";
  return t.hookFailed ? "hookFailed" : "testCodeFailure";
}

// the failure of `t` as the error Node reports it with: its own when it
// is already the runner's, else the runner's around what was thrown
function __tap_failure(indent: string, t: TestNode): string {
  if (t.threw && t.error instanceof Error && (t.error as any).code === "ERR_TEST_FAILURE")
    return __tap_yaml(indent, null, t.error, new Set());
  const type = __tap_failure_type(t);
  let cause: any = t.error;
  if (!t.threw) {
    let failed = 0;
    for (const c of t.children) if (!c.passed && c.todo === undefined) failed++;
    cause = failed + (failed > 1 ? " subtests failed" : " subtest failed");
  }
  const message = cause?.message ?? cause;
  const e: any = new Error(typeof message === "string" ? message : "");
  e.failureType = type;
  e.cause = cause;
  e.code = "ERR_TEST_FAILURE";
  if (typeof message !== "string") e.message = message;
  return __tap_yaml(indent, null, e, new Set());
}

export function reportStart(t: TestNode): void {
  __lines.push(__tap_indent(t.nesting) + "# Subtest: " + __tap_escape(t.name) + "\n");
}

export function reportEnd(t: TestNode): void {
  const indent = __tap_indent(t.nesting);
  if (t.reported > 0) __lines.push(__tap_indent(t.nesting + 1) + "1.." + t.reported + "\n");
  const n = ++t.parent.reported;
  if (t.nesting === 0) __tap_top = n;
  let line = indent + (t.passed ? "ok " : "not ok ") + n + " " + __tap_escape("- " + t.name);
  if (t.skip !== undefined) line += __tap_directive("SKIP", t.skip);
  else if (t.todo !== undefined) line += __tap_directive("TODO", t.todo);
  let block = indent + "  ---\n";
  block += __tap_yaml(indent, "duration_ms", t.duration, new Set());
  block += __tap_yaml(indent, "type", t.suite ? "suite" : "test", new Set());
  if (!t.passed) block += __tap_failure(indent, t);
  __lines.push(line + "\n" + block + indent + "  ...\n");
  const notes: any[] = t.note === undefined ? [] : Array.isArray(t.note) ? t.note : [t.note];
  for (const note of notes) __lines.push(indent + "# " + __tap_escape(`${note}`) + "\n");
  __count(t);
}

// what the run prints once it is over
export function reportSummary(durationMs: number): string {
  if (process.env.TORAJS_TEST_CONTEXT === "child") {
    return "\u0001torajs-tap\n" + __lines.join("") + "\u0001torajs-test " +
      [counts.tests, counts.suites, counts.pass, counts.fail, counts.cancelled, counts.skipped, counts.todo].join(" ") + "\n";
  }
  let out = "TAP version 13\n" + __lines.join("") + "1.." + __tap_top + "\n";
  out += "# tests " + counts.tests + "\n";
  out += "# suites " + counts.suites + "\n";
  out += "# pass " + counts.pass + "\n";
  out += "# fail " + counts.fail + "\n";
  out += "# cancelled " + counts.cancelled + "\n";
  out += "# skipped " + counts.skipped + "\n";
  out += "# todo " + counts.todo + "\n";
  out += "# duration_ms " + durationMs + "\n";
  return out;
}
"##;

#[cfg(test)]
mod tests {
    #[test]
    fn each_edit_finds_its_text_once() {
        let test = super::super::node_test_context::MODULE.concat();
        for (from, to) in super::TEST_EDITS {
            assert_eq!(test.matches(from).count(), 1, "{from}");
            assert!(super::splice_test(test.clone()).contains(to));
        }
        let node = super::super::node_test_report::NODE_SRC;
        assert_eq!(node.matches(super::FIELD_AFTER).count(), 1);
        assert!(super::source().contains("hookFailed: boolean = false;"));
    }
}

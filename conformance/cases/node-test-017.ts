// exit-code: 1
// normalize: test-durations
// node:test: `t.diagnostic(message)` adds a line to a test's report,
// under the test's own line (and its subtests'), at its indent, in the
// order they were added; the message is converted to a string as is, a
// newline in it is printed as it stands, and a failing or skipped test
// keeps its lines. The expected output is Node 26's, run with
// --stack-trace-limit=0, with its `test at file:line:column` lines left out
import { test, describe, it } from "node:test";

test("diag", async (t) => {
  t.diagnostic("first note");
  t.diagnostic(42);
  t.diagnostic("multi\nline");
  await t.test("sub", (u) => u.diagnostic("sub note"));
  t.diagnostic("after sub");
});
test("diag fail", (t) => {
  t.diagnostic("before failing");
  throw new Error("x");
});
test("diag values", (t) => {
  t.diagnostic({ a: 1 });
  t.diagnostic(undefined);
  t.diagnostic(null);
  t.diagnostic([1, 2]);
});
describe("suite", () => {
  it("nested", async (t) => {
    await null;
    t.diagnostic("in a suite");
  });
});
test("diag skip", (t) => {
  t.diagnostic("noted");
  t.skip("why");
});

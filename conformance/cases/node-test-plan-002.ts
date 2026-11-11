// exit-code: 1
// normalize: test-durations
// node:test: a test's `plan` option is its plan as it starts, unless
// its function sets one; `0` sets none. A subtest's own plan is apart
// from its test's, and a subtest started without `await` counts toward
// its test's plan as it starts. The expected output is Node 27's
// (v27.0.0-alpha.0.0.0), run with --stack-trace-limit=0, with its
// `test at file:line:column` lines left out
import { describe, it, test } from "node:test";

test("option met", { plan: 2 }, (t) => {
  t.assert.ok(true);
  t.assert.equal(1, "1");
});
test("option missed", { plan: 2 }, (t) => {
  t.assert.ok(true);
});
test("option zero is no plan", { plan: 0 }, (t) => {
  t.assert.ok(true);
});
test("nested plans", (t) => {
  t.plan(2);
  t.test("child", { plan: 1 }, (c) => {
    c.assert.ok(true);
    c.assert.ok(true);
  });
  t.test("other child", (c) => {
    c.plan(1);
    c.assert.notStrictEqual(1, 2);
  });
});
describe("in a suite", () => {
  it("planned", { plan: 1 }, (t) => {
    t.assert.deepStrictEqual({ a: [1] }, { a: [1] });
  });
});

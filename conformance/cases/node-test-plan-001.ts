// exit-code: 1
// normalize: test-durations
// node:test: a test's plan counts its context's `assert` checks and the
// subtests its context starts, and fails the test with Node's message
// once its function and subtests have finished on another count; an
// `assert` object counts toward the plan its test had when it was made;
// a second plan, and a count or options Node's checks refuse, throw;
// with `wait` the test waits for its count. The expected output is
// Node 27's (v27.0.0-alpha.0.0.0), run with --stack-trace-limit=0, with
// its `test at file:line:column` lines left out
import { test } from "node:test";

test("exact", (t) => {
  t.plan(2);
  t.assert.ok(true);
  t.assert.strictEqual(1, 1);
});
test("short", (t) => {
  t.plan(2);
  t.assert.ok(true);
});
test("over", (t) => {
  t.plan(1);
  t.assert.ok(true);
  t.assert.ok(true);
});
test("subtests count", async (t) => {
  t.plan(3);
  t.assert.ok(true);
  await t.test("s1", () => {});
  await t.test("s2", (u) => {
    u.assert.ok(true);
  });
});
test("assert made before the plan", (t) => {
  const a = t.assert;
  t.plan(1);
  a.ok(true);
});
test("twice", (t) => {
  t.plan(1);
  try {
    t.plan(1);
  } catch (e: any) {
    console.log("twice:", e.code, e.failureType, e.message);
  }
  t.assert.ok(true);
});
test("refused counts", (t) => {
  for (const v of [-1, 1.5, "2", undefined, NaN, 4294967296]) {
    try {
      (t as any).plan(v);
    } catch (e: any) {
      console.log("count:", String(v), e.code, e.name, e.message);
    }
  }
});
test("refused options", (t) => {
  for (const o of [5, null, [], { wait: "x" }, { wait: -1 }]) {
    try {
      (t as any).plan(1, o);
    } catch (e: any) {
      console.log("options:", e.code, e.name, e.message);
    }
  }
});
test("waits for its count", (t) => {
  t.plan(2, { wait: true });
  t.assert.ok(true);
  const later = async () => {
    for (let i = 0; i < 50; i++) await null;
    t.assert.ok(true);
  };
  later();
});
test("a failing check counts and fails first", (t) => {
  t.plan(1);
  t.assert.strictEqual(1, 2);
});
test("zero", (t) => {
  t.plan(0);
});
test("zero but one", (t) => {
  t.plan(0);
  t.assert.ok(1);
});
console.log("declared");

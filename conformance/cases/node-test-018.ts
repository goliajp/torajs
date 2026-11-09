// exit-code: 1
// normalize: test-durations
// node:test: a test's context, further. A subtest waits for its test's
// own `before` hook, an async one included, and fails with the hook's
// error, its function not called, when the hook throws or rejects (the
// test fails with it too). `skip` and `todo` share one message, the last
// given: a `todo()` after a `skip("s")` shows SKIP. A subtest of a test
// marked todo is todo. Each subtest, at any depth, runs the root's and
// every enclosing test's `beforeEach` hooks, outermost first, and their
// `afterEach` hooks, innermost first. A diagnostic becomes a string as
// the test reports. The expected output is Node 27's, run with
// --stack-trace-limit=0, with its `test at file:line:column` lines left out
import { test, beforeEach, afterEach } from "node:test";

beforeEach(() => console.log("root beforeEach"));
afterEach(() => console.log("root afterEach"));

test("async before", async (t) => {
  t.before(async () => {
    for (let i = 0; i < 20; i++) await null;
    console.log("before done");
  });
  await t.test("child", () => console.log("child runs"));
});
test("before rejects", async (t) => {
  t.before(async () => {
    await null;
    throw new Error("before boom");
  });
  await t.test("c1", () => console.log("c1 body"));
  await t.test("c2", () => console.log("c2 body"));
  console.log("parent continues");
});
test("sync before throws", async (t) => {
  t.before(() => {
    throw new Error("sync boom");
  });
  console.log("after sync before");
  await t.test("c3", () => console.log("c3 body"));
});
test("skip then todo", (t) => {
  t.skip("s");
  t.todo("t");
});
test("skip then bare todo", (t) => {
  t.skip("s");
  t.todo();
});
test("todo then bare skip", (t) => {
  t.todo("t");
  t.skip();
});
test("parent todo", async (t) => {
  t.todo("pt");
  await t.test("kid", () => {
    throw new Error("kid fails");
  });
});
test("a", async (t) => {
  t.beforeEach((c) => console.log("a beforeEach 1", c.name));
  t.afterEach((c) => console.log("a afterEach 1", c.name));
  await t.test("b", async (u) => {
    u.beforeEach((c) => console.log("b beforeEach", c.name));
    u.afterEach((c) => console.log("b afterEach", c.name));
    await u.test("c", async (v) => {
      console.log("in c");
      await v.test("d", () => console.log("in d"));
    });
  });
  t.beforeEach((c) => console.log("a beforeEach 2", c.name));
  await t.test("e", async (u) => {
    await u.test("f", () => console.log("in f"));
  });
});
test("diag value", (t) => {
  const o = {
    v: 1,
    toString() {
      return "v=" + this.v;
    },
  };
  t.diagnostic(o);
  o.v = 2;
});

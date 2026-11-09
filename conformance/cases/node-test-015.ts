// exit-code: 1
// normalize: test-durations
// node:test: a test's context's own hooks. `t.before` runs at once,
// `t.beforeEach` and `t.afterEach` run around each of its subtests,
// inside the root's, and `t.after` runs once the test, its subtests and
// the root's `afterEach` hooks have, in the order they were added, even
// when the test failed; an `after` hook that throws fails the test. Each
// is called on the context and handed it (a subtest's, for the `each`
// hooks). The expected output is Node 26's, run with
// --stack-trace-limit=0, with its `test at file:line:column` lines left out
import { test, describe, it, beforeEach, afterEach } from "node:test";

beforeEach(() => console.log("root beforeEach"));
afterEach(() => console.log("root afterEach"));

test("ctx hooks", async (t) => {
  t.before((c) => console.log("t.before", c.name));
  t.after((c) => console.log("t.after 1", c.name));
  t.after(() => console.log("t.after 2"));
  t.beforeEach((c) => console.log("t.beforeEach", c.name));
  t.afterEach((c) => console.log("t.afterEach", c.name));
  console.log("body");
  await t.test("sub a", () => console.log("in sub a"));
  await t.test("sub b", () => console.log("in sub b"));
  console.log("body end");
});

test("after on failure", (t) => {
  t.after(() => console.log("after runs on failure"));
  throw new Error("boom");
});

test("after throws", (t) => {
  t.after(() => {
    throw new Error("after broke");
  });
});

test("after async", (t) => {
  t.after(async () => {
    await null;
    console.log("async after done");
  });
});

test("before rejects", async (t) => {
  t.before(async () => {
    throw new Error("before broke");
  });
  console.log("body runs on");
});

describe("suite", () => {
  it("in suite", (t) => {
    t.after(() => console.log("after in suite", t.name));
  });
});

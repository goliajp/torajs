// exit-code: 1
// normalize: test-durations
// node:test: `t.skip()` and `t.todo()` called from a test's own function
// mark the running test, which runs on: its line carries the message
// when that is a non-empty string, a skip wins over a todo, the two
// share one message and the last given is shown, a skipped test that throws is counted
// skipped yet listed as failing (and fails a test it is a subtest of),
// a todo test that throws is not a failure, and a skipped test's
// subtests still run. The expected output is Node 26's, run with
// --stack-trace-limit=0, with its `test at file:line:column` lines left out
import { test, describe, it } from "node:test";

test("skip no msg", (t) => {
  t.skip();
  console.log("still runs after skip");
});
test("skip msg", (t) => {
  t.skip("not on this platform");
});
test("skip then throw", (t) => {
  t.skip("x");
  throw new Error("after skip");
});
test("todo no msg", (t) => {
  t.todo();
});
test("todo msg then throw", (t) => {
  t.todo("later");
  throw new Error("not done");
});
test("skip and todo", (t) => {
  t.todo("t");
  t.skip("s");
});
test("skip twice", (t) => {
  t.skip("first");
  t.skip("second");
});
test("skip number", (t) => {
  t.skip(42);
});
test("skip empty", (t) => {
  t.skip("");
});
test("parent", async (t) => {
  t.skip("parent skipped");
  await t.test("child", () => console.log("child runs"));
});
test("outer", async (t) => {
  await t.test("inner skip throw", (u) => {
    u.skip();
    throw new Error("inner");
  });
});
describe("suite", () => {
  it("in suite", (t) => {
    t.skip("suite skip");
  });
  it("todo then skip throws", (t) => {
    t.todo();
    t.skip();
    throw new Error("x");
  });
});
test("async skip", async (t) => {
  await null;
  t.skip("after an await");
});

// exit-code: 1
// normalize: test-durations
// node:test subtests: `t.test` returns a promise, starts at once unless a
// sibling is running, runs the hooks that apply to its test and nests in
// the report; a test ends once its subtests have, awaited or not, and
// fails when one does; `test` called from a running test is a subtest of
// it; a subtest still running when its test's function throws is
// cancelled; the expected output is Node's, run with
// --stack-trace-limit=0, with its `test at file:line:column` lines left out
import { afterEach, beforeEach, describe, it, test } from "node:test";

test("no hooks", async (t: any) => {
  console.log("a");
  const p = t.test("c1", () => console.log("in c1"));
  console.log("b", typeof p.then);
  t.test("c2", () => console.log("in c2"));
  console.log("c");
  test("g1", () => console.log("in g1"));
  console.log("d");
  console.log("resolved to", await p);
  await null;
  test("g2", () => console.log("in g2"));
  t.test("c3", async (t2: any) => {
    console.log("in c3", t2.name);
    t2.test("c3a", () => console.log("in c3a"));
    test("g3", () => console.log("in g3"));
  });
  console.log("e");
});
test("parent throws after starting a child", (t: any) => {
  t.test("orphan", () => console.log("in orphan"));
  t.test("queued orphan", () => console.log("never"));
  throw new Error("parent broke");
});
test("child fails, parent fine", async (t: any) => {
  await t.test("bad", () => {
    throw new Error("bad child");
  });
  await t.test("todo bad", { todo: "later" }, () => {
    throw new Error("todo child");
  });
  await t.test("skipped child", { skip: "nope" }, () => console.log("never"));
});
test("only a todo child fails", async (t: any) => {
  await t.test("todo bad 2", { todo: true }, () => {
    throw new Error("todo child 2");
  });
});
describe("with hooks", () => {
  beforeEach((t: any) => console.log("beforeEach", t.name));
  afterEach((t: any) => console.log("afterEach", t.name));
  it("awaited", async (t: any) => {
    console.log("parent start");
    await t.test("child one", () => console.log("in child one"));
    await t.test("with grandchildren", async (t2: any) => {
      await t2.test("grandchild", () => console.log("in grandchild"));
    });
    console.log("parent end");
  });
  it("not awaited", (t: any) => {
    t.test("sync child a", () => console.log("in sync child a"));
    t.test("sync child b", () => console.log("in sync child b"));
    console.log("parent body done");
  });
  it("not awaited async child", (t: any) => {
    t.test("async child", async () => {
      await null;
      await null;
      console.log("in async child after awaits");
    });
  });
});
test("last", () => console.log("in last"));

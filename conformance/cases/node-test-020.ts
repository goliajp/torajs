// exit-code: 1
// normalize: test-durations
// node:test: a test's subtest waits for the test's own `before` hooks
// even when it is skipped, and so does a suite declared in the test.
// When a hook throws or rejects, each of them fails with its error: a
// skipped one is still counted skipped and listed among the failures, a
// suite's tests are cancelled, and a subtest's function is not called
// while the `afterEach` hooks around it still run. The expected output
// is Node 27's, run with --stack-trace-limit=0, with its
// `test at file:line:column` lines left out
import { describe, it, test } from "node:test";

test("p", async (t) => {
  t.before(async () => {
    await null;
    throw new Error("bb");
  });
  await t.test("skipped kid", { skip: true }, () => console.log("skipped kid body"));
  await t.test("todo kid", { todo: true }, () => console.log("todo kid body"));
});

test("q", async (t) => {
  t.before(async () => {
    for (let i = 0; i < 10; i++) await null;
    console.log("q before done");
  });
  describe("d", () => {
    console.log("d body");
    it("di", () => console.log("di body"));
  });
  await t.test("skipped kid2", { skip: true }, () => console.log("skipped kid2 body"));
  console.log("q after skipped kid2");
});

test("u", async (t) => {
  t.before(async () => {
    await null;
    throw new Error("ub");
  });
  t.beforeEach((c: any) => console.log("beforeEach", c.name));
  t.afterEach((c: any) => console.log("afterEach", c.name));
  describe("e", () => {
    it("ei", () => console.log("ei body"));
  });
  describe.skip("f", () => {
    it("fi", () => console.log("fi body"));
  });
  await t.test("k", () => console.log("k body"));
  await t.test("s", { skip: true }, () => console.log("s body"));
});

// exit-code: 1
// normalize: test-durations
// node:test run on its own: a subtest marked `only` picks among its
// test's subtests and leaves the tests beside that test alone; a
// subtest started through the context of a test that has finished runs
// at the root and fails, keeping that error over its own; the expected
// output is Node's, run with --stack-trace-limit=0, with its `test at
// file:line:column` lines left out
import { test } from "node:test";

let saved: any;

test("parent", async (t: any) => {
  await t.test("before the mark", () => console.log("in before the mark"));
  await t.test("marked", { only: true }, () => console.log("in marked"));
  await t.test("after the mark", () => console.log("never after the mark"));
  await t.test("nested", { only: true }, async (u: any) => {
    await u.test("inner before the mark", () => console.log("in inner before the mark"));
    await u.test("inner marked", { only: true }, () => console.log("in inner marked"));
    await u.test("inner after the mark", () => console.log("never inner after the mark"));
  });
});

test("beside the parent", (t: any) => {
  console.log("in beside the parent");
  saved = t;
});

test("starts a late subtest", () => {
  console.log("in starts a late subtest");
  saved.test("late", () => console.log("in late"));
  saved.test("late and throws", () => {
    console.log("in late and throws");
    throw new Error("own error");
  });
});

test("after the late one", () => console.log("in after the late one"));


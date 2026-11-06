// exit-code: 1
// normalize: test-durations
// node:test run on its own with tests marked `only` (test.only, it.only,
// describe.only and the `only` option): what is not marked and holds
// nothing marked is left out, unreported, when anything else beside it
// is marked, and a marked suite that marks none of its own runs them all;
// suite bodies still run as they are declared; the expected output is
// Node's, run with --stack-trace-limit=0, with its `test at
// file:line:column` lines left out
import { after, before, beforeEach, describe, it, test } from "node:test";

console.log("top");
beforeEach((t: any) => console.log("root beforeEach", t.name));
test("plain", () => console.log("never plain"));
test.only("marked", () => console.log("in marked"));
test("option", { only: true }, () => console.log("in option"));
test("option false", { only: false }, () => console.log("never option false"));
it.only("it marked", () => console.log("in it marked"));
test.skip("skipped", () => console.log("never"));
test.todo("todo plain");
describe("holds a marked test", () => {
  console.log("holds body");
  before(() => console.log("holds before"));
  after(() => console.log("holds after"));
  it("left", () => console.log("never left"));
  describe("deeper", () => {
    it("deeper left", () => console.log("never deeper left"));
    it.only("deeper kept", () => console.log("in deeper kept"));
  });
});
describe.only("marked suite", () => {
  console.log("marked suite body");
  it("child 1", () => console.log("in child 1"));
  it.skip("child skipped", () => {});
  it.todo("child todo");
  it("child fails", () => {
    throw new Error("child failed");
  });
  describe("nested plain", () => {
    it("deep", () => console.log("in deep"));
  });
});
describe.only("marked suite marking one", () => {
  it("sibling", () => console.log("never sibling"));
  describe("inner", () => {
    it.only("inner kept", () => console.log("in inner kept"));
    it("inner left", () => console.log("never inner left"));
  });
});
describe("nothing marked", () => {
  console.log("nothing marked body");
  before(() => console.log("never before"));
  it("z", () => console.log("never z"));
});
test.only("subtests", async (t: any) => {
  await t.test("before a marked one", () => console.log("in before a marked one"));
  await t.test("marked subtest", { only: true }, () => console.log("in marked subtest"));
  await t.test("after a marked one", () => console.log("never after a marked one"));
});
console.log("top end");

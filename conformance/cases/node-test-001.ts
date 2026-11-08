// exit-code: 1
// normalize: test-durations
// node:test with the spec reporter: nested suites, pass / fail / skip /
// todo, hook order and async tests; the expected output is Node's, run
// with --stack-trace-limit=0, with its `test at file:line:column`
// lines left out
import test, { after, afterEach, before, beforeEach, describe, it } from "node:test";
import assert from "node:assert";

console.log("top start");
before(() => console.log("root before"));
after(() => console.log("root after"));
beforeEach((t: any) => console.log("root beforeEach", t.name));

test("sync pass", () => {
  console.log("in sync pass");
});
console.log("after the first test");
test("sync fail", () => {
  assert.strictEqual(1, 2);
});
test("async pass", async () => {
  await Promise.resolve();
  console.log("in async pass");
});
test("async fail", async () => {
  await Promise.resolve();
  throw new TypeError("rejected");
});
test("throws a string", () => {
  throw "plain";
});
test.skip("skipped", () => {
  console.log("never");
});
test.todo("todo passing");
test("skip with a reason", { skip: "not now" }, () => {});
test("todo failing", { todo: "later" }, () => {
  throw new Error("expected for now");
});
test("context", (t: any) => {
  console.log("named", t.name);
});

describe("outer", () => {
  console.log("outer body");
  before(() => console.log("outer before"));
  after(() => console.log("outer after"));
  beforeEach(() => console.log("outer beforeEach"));
  afterEach(() => console.log("outer afterEach"));
  it("inner a", () => {});
  describe("nested", () => {
    beforeEach(() => console.log("nested beforeEach"));
    afterEach(() => console.log("nested afterEach"));
    it("deep", () => {});
    it("deep fail", () => {
      throw new Error("boom");
    });
  });
  it("inner b", async () => {
    await null;
  });
});

describe("all pass", () => {
  it("one", () => {});
});
console.log("top end");

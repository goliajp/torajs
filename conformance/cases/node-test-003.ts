// exit-code: 1
// normalize: test-durations
// node:test: describe.skip and describe.todo, and a suite whose body
// throws or rejects: the suite fails, the tests it declared are cancelled
// and the rest still run; the expected output is Node's, run with
// --stack-trace-limit=0, with its `test at file:line:column` lines left out
import { describe, it, test } from "node:test";

describe.skip("skipped suite", () => {
  console.log("skipped suite body");
  it("inner", () => console.log("never"));
});
describe.todo("todo suite", () => {
  it("inner todo", () => {});
  it("inner todo failing", () => {
    throw new Error("not yet");
  });
});
describe("throws in body", () => {
  it("before the throw", () => console.log("never"));
  describe("nested before the throw", () => {
    it("nested", () => console.log("never"));
  });
  throw new Error("body broke");
});
describe("rejects in body", async () => {
  it("declared first", () => console.log("never"));
  await null;
  throw new TypeError("body rejected");
});
test("still runs", () => console.log("in still runs"));

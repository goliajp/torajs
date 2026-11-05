// exit-code: 1
// normalize: test-durations
// node:test: afterEach hooks run innermost suite first and in declaration
// order within a suite, a test or hook taking `(t, done)` finishes when
// done is called and fails with the error passed to it, and a suite whose
// body returns a promise collects the tests it declares after an await;
// the expected output is Node's, run with --stack-trace-limit=0, with its
// `test at file:line:column` lines left out
import { afterEach, beforeEach, describe, it, test } from "node:test";

afterEach(() => console.log("root afterEach 1"));
afterEach(() => console.log("root afterEach 2"));

describe("hooks", () => {
  beforeEach(() => console.log("outer beforeEach 1"));
  beforeEach(() => console.log("outer beforeEach 2"));
  afterEach(() => console.log("outer afterEach 1"));
  afterEach(() => console.log("outer afterEach 2"));
  describe("inner", () => {
    beforeEach(() => console.log("inner beforeEach 1"));
    afterEach(() => console.log("inner afterEach 1"));
    afterEach(() => console.log("inner afterEach 2"));
    it("deep", () => console.log("in deep"));
  });
});

describe("callbacks", () => {
  beforeEach((t: any, done: any) => {
    console.log("callback beforeEach", t.name);
    Promise.resolve().then(() => done());
  });
  it("done later", (t: any, done: any) => {
    Promise.resolve()
      .then(() => null)
      .then(() => {
        console.log("done later in", t.name);
        done();
      });
  });
  it("done with an error", (t: any, done: any) => {
    Promise.resolve().then(() => done(new RangeError("from done")));
  });
  it("done at once", (_t: any, done: any) => {
    done();
  });
  it("one parameter is not a callback", (_t: any) => {});
});

describe("async body", async () => {
  console.log("body start");
  it("declared before the await", () => {});
  await Promise.resolve();
  console.log("body resumed");
  it("declared after the await", () => console.log("in after the await"));
  await null;
  await null;
  describe("nested after two awaits", () => {
    it("nested test", () => {});
  });
});
test("sibling", () => console.log("in sibling"));
describe("pending a", async () => {
  await null;
  it("a after the await", () => {});
});
describe("pending b", async () => {
  await null;
  it("b after the await", () => {});
  await null;
  it("b after two awaits", () => {});
});
console.log("top end");

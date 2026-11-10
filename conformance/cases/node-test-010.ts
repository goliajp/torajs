// normalize: test-durations
// node:test: a test's function, and a `beforeEach` or `afterEach` hook,
// is called on the test's context, the same object it is handed: `this`
// there is the context, so a mock made
// through `this.mock` is the test's; the functions are declarations, as
// tr does not yet track `this` in a function expression handed to a
// call; the expected output is Node's
import { afterEach, beforeEach, describe, it, test } from "node:test";

function before(this: any, t: any) {
  console.log("beforeEach this is t:", this === t, this.name);
}
function after(this: any, t: any) {
  console.log("afterEach this is t:", this === t);
}
function inSuite(this: any, t: any) {
  console.log("it this is t:", this === t, this.name);
}
function plain(this: any, t: any) {
  console.log("this is t:", this === t, this.name, Object.getPrototypeOf(this) === Object.getPrototypeOf(t));
}
function doneForm(this: any, t: any, done: any) {
  console.log("done this is t:", this === t);
  done();
}
let outer: any;
function sub(this: any, u: any) {
  console.log("sub this is u:", this === u, this !== outer, this.name);
}
async function outerTest(this: any, t: any) {
  outer = this;
  await t.test("sub", sub);
}
function mockThroughThis(this: any) {
  const f = this.mock.fn((x: number) => x * 2);
  console.log("mocked", f(3), f.mock.callCount());
}

describe("hooks", () => {
  beforeEach(before);
  afterEach(after);
  it("in a suite", inSuite);
});

test("plain", plain);
test("done form", doneForm);
test("outer", outerTest);
test("mock through this", mockThroughThis);

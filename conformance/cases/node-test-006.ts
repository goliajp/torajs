// normalize: test-durations
// node:test mocks: mock.fn records each call's arguments, result, error,
// this and target, takes implementations for every call or for one, and
// goes back to its original on restore or after `times` calls;
// mock.method replaces a method until it is restored; restoreAll and
// reset; a test context's mock is restored once the test ends; the
// expected output is Node's, run with --stack-trace-limit=0
import { mock, test } from "node:test";
import assert from "node:assert";

function add(a: number, b: number): number {
  return a + b;
}

const f = mock.fn(add);
console.log(f(1, 2), f(3, 4));
console.log(f.mock.callCount(), f.mock.calls.length);
const first = f.mock.calls[0];
console.log(first.arguments, first.result, first.error, first.this, first.target);
console.log(typeof first.stack, first.stack instanceof Error, Object.keys(first).join(","));
console.log(f.name, f.length, Object.keys(f));
f.mock.calls.pop();
console.log("calls is a copy", f.mock.calls.length);

const empty = mock.fn();
console.log(empty(5), empty.mock.calls[0].arguments, empty.mock.calls[0].result, empty.name, empty.length);

const thrower = mock.fn(() => {
  throw new RangeError("bad");
});
try {
  thrower(1);
} catch (e) {
  console.log("caught", (e as Error).message);
}
console.log(thrower.mock.calls[0].result, (thrower.mock.calls[0].error as Error).message);

const g = mock.fn(add, (a: number, b: number) => a * b);
console.log(g(2, 5));
g.mock.mockImplementation((a: number, b: number) => a - b);
console.log(g(2, 5));
g.mock.mockImplementationOnce(() => 100);
console.log(g(2, 5), g(2, 5));
g.mock.mockImplementationOnce(() => 7, 5);
console.log(g(1, 1), g(1, 1), g(1, 1), g(1, 1));
console.log(g.mock.callCount());
g.mock.resetCalls();
console.log(g.mock.callCount(), g.mock.calls.length);
g.mock.restore();
console.log(g(2, 5));

const twice = mock.fn(add, () => 9, { times: 2 });
console.log(twice(1, 1), twice(1, 1), twice(1, 1));
const options = mock.fn(add, { times: 1 });
console.log(options(2, 2), options.mock.callCount());

const obj = {
  base: 10,
  get(n: number): number {
    return this.base + n;
  },
};
const m = mock.method(obj, "get");
console.log(obj.get(1), m.mock.callCount(), m.mock.calls[0].this === obj, obj.get === m);
const impls = {
  times(this: any, n: number): number {
    return this.base * n;
  },
};
const m2 = mock.method(obj, "get", impls.times);
console.log(obj.get(3));
m2.mock.restore();
console.log(obj.get(3), obj.get === m);
m.mock.restore();
console.log(obj.get(3), obj.get === m);

const obj2: any = { hello: () => "hi" };
mock.method(obj2, "hello", () => "mocked");
console.log(obj2.hello());
mock.restoreAll();
console.log(obj2.hello());

const h = mock.fn(add);
h(1, 1);
mock.reset();
console.log(h.mock.callCount(), h(1, 1));

let saved: any = null;
test("context mock", (t: any) => {
  const o: any = { say: () => "real" };
  const sm = t.mock.method(o, "say", () => "fake");
  const tf = t.mock.fn(() => 1);
  tf();
  console.log(o.say(), sm.mock.callCount(), tf.mock.callCount(), t.mock === t.mock);
  saved = o;
});
test("after context mock", () => {
  console.log(saved.say());
  assert.strictEqual(test.mock, mock);
});

// normalize: test-durations
// node:test mocks reached past a plain member read: a context's mock
// read off what its valueOf returns, a test declared through a bound
// `test`, and whether `test` holds its own `mock`; the expected output
// is Node's, run with --stack-trace-limit=0
import { test } from "node:test";

console.log("test holds mock:", test.hasOwnProperty("mock"), test.propertyIsEnumerable("mock"));

test("through valueOf", (t: any) => {
  const f = t.valueOf().mock.fn((x: number) => x + 1);
  console.log("result", f(1), f(2));
  console.log("calls", f.mock.callCount());
});

test.bind(null)("through a bound test", (t: any) => {
  const g = t.mock.fn(() => "g");
  g();
  console.log("bound calls", g.mock.callCount());
});

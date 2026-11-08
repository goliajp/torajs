// normalize: test-durations
// node:test: a test's context keeps its members on its prototype, as
// Node's TestContext does: `name` and `mock` are getters there, `test`
// a method, and the context has no own property; the expected output
// is Node's
import { test } from "node:test";

test("context shape", (t: any) => {
  console.log("own", Object.getOwnPropertyNames(t).length, Object.keys(t).length);
  console.log("hasOwn", t.hasOwnProperty("mock"), t.hasOwnProperty("name"), t.hasOwnProperty("test"));
  console.log("in", "mock" in t, "name" in t, "test" in t);
  const p = Object.getPrototypeOf(t);
  console.log("proto", p.constructor.name, Object.getPrototypeOf(p) === Object.prototype);
  const name: any = Object.getOwnPropertyDescriptor(p, "name");
  const mock: any = Object.getOwnPropertyDescriptor(p, "mock");
  const sub: any = Object.getOwnPropertyDescriptor(p, "test");
  console.log("name", typeof name.get, name.set, name.enumerable, name.configurable);
  console.log("mock", typeof mock.get, mock.set, mock.enumerable, mock.configurable);
  console.log("test", typeof sub.value, sub.writable, sub.enumerable, sub.configurable);
  console.log("values", t.name, t.mock === t.mock, typeof t.mock.fn);
});

test("a subtest's context", async (t: any) => {
  await t.test("inner", (u: any) => {
    console.log("same proto", Object.getPrototypeOf(u) === Object.getPrototypeOf(t), u.name, u.hasOwnProperty("mock"));
  });
});

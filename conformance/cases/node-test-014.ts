// normalize: test-durations
// node:test reached through a destructured dynamic import: a test's
// context has its own mock tracker and no own property; the expected
// output is Node's
const { test } = await import("node:test");

test("dynamic context", (t: any) => {
  const f = t.mock.fn((n: number) => n * 2);
  console.log("result", f(21), "calls", f.mock.callCount());
  console.log("own keys", Object.keys(t).length, "name", t.name);
});

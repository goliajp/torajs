// exit-code: 1
// normalize: test-durations
// node:test: a test's context carries `assert`, one object per context
// with a null prototype, whose checks are `assert`'s; a failed check
// fails the test with `assert`'s own error. The expected output is
// Node 27's (v27.0.0-alpha.0.0.0), run with --stack-trace-limit=0, with
// its `test at file:line:column` lines left out
import { test } from "node:test";

const checks = [
  "deepEqual",
  "deepStrictEqual",
  "doesNotMatch",
  "doesNotReject",
  "doesNotThrow",
  "equal",
  "fail",
  "ifError",
  "match",
  "notDeepEqual",
  "notDeepStrictEqual",
  "notEqual",
  "notStrictEqual",
  "ok",
  "rejects",
  "strictEqual",
  "throws",
];

test("the object", (t) => {
  const a: any = t.assert;
  console.log(a === t.assert, Object.getPrototypeOf(a) === null);
  console.log(checks.every((k) => typeof a[k] === "function"));
  console.log(a.ok.name, typeof Object.getOwnPropertyDescriptor(Object.getPrototypeOf(t), "assert")!.get);
});
test("passing checks", async (t) => {
  t.assert.ok(1);
  t.assert.equal(1, "1");
  t.assert.notEqual(1, 2);
  t.assert.strictEqual("a", "a");
  t.assert.deepStrictEqual({ a: [1, 2] }, { a: [1, 2] });
  t.assert.notDeepStrictEqual({ a: 1 }, { a: 2 });
  t.assert.match("abc", /b/);
  t.assert.doesNotMatch("abc", /x/);
  t.assert.ifError(null);
  t.assert.throws(() => {
    throw new TypeError("bad");
  }, TypeError);
  t.assert.doesNotThrow(() => 1);
  await t.assert.rejects(Promise.reject(new Error("no")), /no/);
  await t.assert.doesNotReject(Promise.resolve(1));
  console.log("all passed");
});
test("strictEqual fails", (t) => {
  t.assert.strictEqual(1, 2);
});
test("ok fails", (t) => {
  t.assert.ok(0, "zero is falsy");
});
test("fail fails", (t) => {
  t.assert.fail("boom");
});
test("a subtest's own", async (t) => {
  await t.test("inner", (u) => {
    console.log(u.assert === t.assert);
    u.assert.ok(true);
  });
});

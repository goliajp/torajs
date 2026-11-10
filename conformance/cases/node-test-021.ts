// exit-code: 0
// normalize: test-durations
// node:test: a test or suite takes on its parent's `beforeEach` and
// `afterEach` hooks as they are when it starts. A hook its parent adds
// later still runs for it while the parent runs its own hooks for it,
// but not for its subtests; a subtest that waits behind a sibling
// starts later and takes the later hooks too. A test's own `beforeEach`
// hooks run after the ones it took on, its own `afterEach` hooks before
// them; a suite's hooks reach a suite declared in its body ahead of
// them, and a root hook declared after every test reaches them all.
// The expected output is Node 27's
import { afterEach, beforeEach, describe, it, test } from "node:test";

test("g", async (t) => {
  t.beforeEach((u: any) => console.log("g be1 for", u.name));
  t.afterEach((u: any) => console.log("g ae1 for", u.name));
  const c = t.test("c", async (t2: any) => {
    t2.beforeEach((u: any) => console.log("c be for", u.name));
    t2.afterEach((u: any) => console.log("c ae for", u.name));
    await null;
    await t2.test("gc", () => console.log("gc body"));
  });
  t.beforeEach((u: any) => console.log("g be2 for", u.name));
  t.afterEach((u: any) => console.log("g ae2 for", u.name));
  await c;
  await t.test("d", () => console.log("d body"));
});

test("h", async (t) => {
  t.afterEach((u: any) => console.log("h ae1 for", u.name));
  const c1 = t.test("c1", async (u: any) => {
    await u.test("gc1", () => console.log("gc1 body"));
  });
  const c2 = t.test("c2", async (u: any) => {
    u.afterEach((v: any) => console.log("c2 ae for", v.name));
    await u.test("gc2", () => console.log("gc2 body"));
  });
  t.beforeEach((u: any) => console.log("h be for", u.name));
  t.afterEach((u: any) => console.log("h ae2 for", u.name));
  await c1;
  await c2;
});

describe("s", () => {
  describe("inner", () => {
    beforeEach((u: any) => console.log("inner be for", u.name));
    afterEach((u: any) => console.log("inner ae for", u.name));
    it("x", () => console.log("x body"));
  });
  beforeEach((u: any) => console.log("s be for", u.name));
  afterEach((u: any) => console.log("s ae for", u.name));
});

beforeEach((u: any) => console.log("root be for", u.name));

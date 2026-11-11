// exit-code: 0
// normalize: test-durations
// node:test: a test's context handed to code the compiler cannot
// follow keeps every member, and each works when called there: its
// hooks, `skip`, `todo` and `diagnostic`. The expected output is Node
// 27's, run with --stack-trace-limit=0
import { test } from "node:test";

const hooks = (t: any) => {
  t.before(() => console.log("before", t.name));
  t.beforeEach((c: any) => console.log("beforeEach", c.name));
  t.afterEach((c: any) => console.log("afterEach", c.name));
  t.after(() => console.log("after", t.name));
  return t.test("k", () => console.log("in k"));
};
const marks = (t: any) => {
  t.diagnostic("d");
  t.skip("escaped skip");
};
const later = (t: any) => {
  t.todo();
};
test("hooks", hooks);
test("marks", marks);
test("later", later);

// A library's free reference to a builtin name is the global object's
// property: a module environment holds only that module's own bindings
// (§9.1.1.5), so the entry's declarations of `Map`, `String` and
// `Object` reach neither node:assert's `new Map([...])`, `String(...)`
// and `Object.defineProperty(...)` nor a user library's own reads.
import assert from "node:assert";
import { describe } from "./builtin-shadow-call-008-lib.ts";

function Map(this: any, v: any) {
  this.v = "user map " + v;
}
const String = (v: any): any => "user string " + v;
const Object: any = { tag: "user object" };

try {
  assert.strictEqual(1, 2);
} catch (e: any) {
  console.log(e.name, e.message.split("\n")[0]);
}
try {
  assert.strictEqual(1, 2, "boom");
} catch (e: any) {
  console.log(e.name, e.message.split("\n")[0]);
}
console.log(describe(7));
console.log(new (Map as any)(1).v, String(2), Object.tag);

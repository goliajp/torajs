// The entry's own `function Map` binds `Map` in the entry's module
// environment only (§9.1.1.5): node:assert's `new Map([...])` of its
// message table is still the builtin.
import assert from "node:assert";

function Map(this: any, v: any) {
  this.v = "user " + v;
}

try {
  assert.strictEqual(1, 2);
} catch (e: any) {
  console.log(e.name, e.message.split("\n")[0]);
}
console.log(new (Map as any)(3).v);

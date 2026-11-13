// the object a CommonJS module's exports start as, and an object it
// references that references it back, form a cycle once the module
// writes module.exports to another value: nothing outside the cycle
// reaches either, so the cycle collector reclaims both, and each one's
// cleanup callback runs (after the forced gc in bun; at the program's
// exit checkpoint, after microtasks, in tr)
const f = require("./a.cjs");
const fr = f();
console.log(typeof f, fr instanceof FinalizationRegistry);
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");

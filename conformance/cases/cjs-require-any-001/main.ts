// in a .ts file require() answers any, as tsc types it there: uses the
// required module's shape does not fit (a number read into a string
// binding, a union read into a number binding, a call of a member the
// module never sets) compile and run as they do under Node
const m = require("./lib.cjs");
const s: string = m.n;
console.log(typeof s, s);
const t: number = m.cond ? m.n : m.s;
console.log(typeof t, t);
const g = m.maybe;
console.log(typeof g === "function" ? g() : "not a function");
console.log(m.hello("tr"), Object.keys(m).join(","));
try {
  m.maybe();
} catch (e) {
  console.log((e as Error).name);
}

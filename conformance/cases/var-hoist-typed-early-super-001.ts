// §10.2.11 / §13.3.7 — an object literal whose method reads `super`, held
// by a typed `var` written ahead of its declaration: the literal runs once,
// where the declaration stood, and its methods see it as their home
o = { m(): string { return "early"; } };
console.log(o.m());
var o = { m(): string { return "late " + String(super.toString === Object.prototype.toString); } };
console.log(o.m());
Object.setPrototypeOf(o, { toString(): string { return "p"; } });
console.log(o.m());

function inner(): string {
  q = { m(): string { return "e"; } };
  const first = q.m();
  var q = { m(): string { return "l" + String(super.hasOwnProperty === Object.prototype.hasOwnProperty); } };
  return first + ":" + q.m();
}
console.log(inner());

let count = 0;
function make(): number { count++; return count; }
r = { n: 0, m(): number { return 0; } };
var r = { n: make(), m(): number { return this.n + (super.valueOf ? 100 : 0); } };
console.log(r.m(), count);

// §16.1.7 / §10.2.11 — an unannotated typed `var` written early keeps its
// initializer's type; the initializer runs where it was written, after
// the bindings it reads (a const, a let, a closure capture) exist
o = { v: 2 };
console.log(o.v);
const k = 5;
var o = { v: k };
console.log(o.v);

function z(): number { return y[0] + y.length; }
y = [4];
console.log(z());
let w = 3;
var y = [w, w];
console.log(z(), String(y));

g = (): number => 1;
console.log(g());
const base = 10;
var g = (): number => base + 1;
console.log(g());

function inner(): string {
  p = [1, 2, 3];
  const n = p.length;
  const m = 4;
  var p = [m];
  return n + ":" + String(p);
}
console.log(inner());

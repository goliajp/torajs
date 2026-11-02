// §10.2.11 — an empty array, and object literals with method and arrow
// fields, held by typed `var`s written ahead of their declarations
a = [1];
console.log(a.length);
var a = [];
a.push(3);
console.log(a.length, String(a));

o = { k: 1, m(): number { return this.k; }, f: (): number => 3 };
console.log(o.m(), o.f());
var o = { k: 2, m(): number { return this.k + 10; }, f: (): number => 4 };
console.log(o.m(), o.f());

function t(): number {
  f = () => 1;
  let m = 4;
  var f = () => m;
  return f();
}
console.log(t());

function u(): string {
  b = [];
  b.push("x");
  const n = b.length;
  var b = [];
  return n + ":" + b.length;
}
console.log(u());

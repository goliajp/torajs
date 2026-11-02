// §16.1.7 / §10.2.11 — early writes to a typed `var` that no named
// function reads: directly in the list, through a closure, inside a
// function body, an annotated array, and initializers that run code
a = [9, 8];
console.log(a.length, String(a));
var a = [1];
console.log(a.length);

const g = () => { c = [3, 4]; };
console.log(typeof c);
g();
console.log(c.length, String(c));
var c = [1];
console.log(c.length);

t = [2, 3];
console.log(String(t), t.length);
var t: number[] = [1];
console.log(String(t));

function one(): number { return 1; }
function w(): void { q = [7]; }
w();
console.log(String(q));
var q = [one()];
console.log(String(q));

f = (): number => 9;
console.log(f());
var f = (): number => 1;
console.log(f());

function k(): string {
  b = true;
  const r = String(b);
  var b: boolean = false;
  return r + b;
}
function k2(): string {
  o = { v: 2 };
  const r = o.v;
  var o = { v: 1 };
  return r + ":" + o.v;
}
console.log(k(), k2());

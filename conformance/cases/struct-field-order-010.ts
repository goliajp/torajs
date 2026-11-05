// A value of a class type handed on to an object type or an interface
// may be an instance of another class laying the fields out in another
// order: the object type's receivers read and write those fields by
// name, and release the instance by its own layout.
class N {
  x = 1;
  y = 2;
}
class P {
  y = 7;
  x = 8;
  z = 3;
}
interface I {
  x: number;
  y: number;
}
const n: N = new P();
const o: { x: number; y: number } = n;
console.log(o.x, o.y);
o.x = 5;
o.y += 1;
o.x++;
console.log(o.x, o.y, n.x, n.y);
function rd(v: { x: number }): number {
  return v.x;
}
function wr(v: { x: number }): void {
  v.x = 11;
}
console.log(rd(n), rd(new N()));
wr(n);
console.log(n.x, n.y);
const i: I = n;
i.y = 9;
console.log(i.x, i.y, n.y);
console.log(Object.keys(o).join(","), JSON.stringify(o));
const arr: { x: number }[] = [n, new N()];
console.log(arr.map((e) => e.x).join(","));

class S {
  s = "a";
  b: N = new N();
}
class T {
  b: N = new N();
  s = "t";
}
function mk(k: number): S {
  if (k % 2 === 0) return new T();
  return new S();
}
function hold(v: { s: string; b: N }, k: number): number {
  v.s = "s" + String(k);
  v.b = new N();
  v.b.x = k;
  return v.b.x + v.s.length;
}
let sum = 0;
let last = "";
for (let k = 0; k < 2000; k++) {
  const s: S = mk(k);
  const w: { s: string; b: N } = s;
  sum += hold(w, k);
  last = w.s + s.s;
}
console.log(sum, last);

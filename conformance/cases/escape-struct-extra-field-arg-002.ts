// Bindings of object types wider than, or ordered unlike, a struct
// parameter's type, passed to callees that read through it: extra
// fields before and after, reordered fields, a nested wider struct,
// a method call on a field; and a fresh literal kept in an array.
const v = { a: 1, b: { k: 3 } };
function f(o: { b: { k: number } }): number {
  return o.b.k;
}
console.log(f(v));
const w = { b: { k: 4 }, a: "x" };
console.log(f(w));
const r = { y: 2, x: 1 };
function sum(p: { x: number; y: number }): number {
  return p.x * 10 + p.y;
}
console.log(sum(r));
const n = { b: { z: true, k: 5 }, c: 0 };
console.log(f(n));
function name(o: { name: string }): string {
  return o.name.toUpperCase();
}
const u = { id: 9, name: "ann" };
console.log(name(u), u.id);
const kept: { b: { k: number } }[] = [];
function keep(o: { b: { k: number } }): void {
  kept.push(o);
}
keep({ b: { k: 1 } });
console.log(kept.length, kept[0].b.k);

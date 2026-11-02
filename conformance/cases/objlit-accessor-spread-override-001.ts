// §13.2.5.5 — object literal members define their properties in source
// order. A spread copies with CreateDataProperty (§7.3.25), and so does a
// later `x: v`: either replaces an earlier accessor `x` with a data
// property, setter included. An accessor after a data member replaces it
// the same way, and the property keeps its place in key order.
const c = { x: 9, y: "c" };
const d = { x: 11 };

const a = { get x() { return 6 }, ...c };
console.log(a.x, a.y, Object.keys(a).join(), JSON.stringify(a));

const b = { ...c, get x() { return 6 } };
console.log(b.x, Object.keys(b).join(), JSON.stringify(b));

let store = 0;
const s = { get x() { return store }, set x(v: number) { store = v * 100 }, ...c };
s.x = 1;
console.log(s.x, store);

let n = 0;
const once = { ...{ get x() { n++; return n } } };
console.log(once.x, once.x, n);

const lit = { get x() { return 6 }, x: 9 };
const lit2 = { x: 9, get x() { return 6 } };
console.log(lit.x, lit2.x, JSON.stringify(lit2));

const mid = { a: 0, get x() { return 6 }, b: 1, ...d };
console.log(Object.keys(mid).join(), JSON.stringify(mid));

const setOnly = { ...c, set x(v: number) { console.log("set", v) } };
console.log(setOnly.x, Object.keys(setOnly).join());
setOnly.x = 3;

const again = { ...c, get x() { return 6 }, ...d };
console.log(again.x, JSON.stringify(again));

const typed: { x: number; y: string } = { get x() { return 6 }, ...c };
console.log(typed.x, typed.y);

function mk(k: number) {
  return { get x() { return k * 2 }, set x(v: number) { k = v }, ...c };
}
const m = mk(5);
m.x = 4;
console.log(m.x, JSON.stringify(Object.getOwnPropertyDescriptor(m, "x")));

let total = 0;
for (let i = 0; i < 1000; i++) {
  const t = { get x() { return i }, ...d };
  total += t.x;
}
console.log(total);

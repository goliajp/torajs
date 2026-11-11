// sec 13.2.5.5 / B.3.1: `__proto__: v` in an object literal sets
// [[Prototype]] when v is an object or null, and a type annotation on
// the binding converts nothing (sec 14.3.1.2) — the binding holds the
// very object the literal built, prototype included
type T = { a: number };
const o: { a: number } = { __proto__: null, a: 1 };
console.log(Object.getPrototypeOf(o) === null, "toString" in o, "hasOwnProperty" in o);
console.log(typeof (o as any).toString, typeof (o as any).hasOwnProperty);
console.log(o.a, Object.keys(o).join(","), JSON.stringify(o));
const ks: string[] = [];
for (const k in o) ks.push(k);
console.log(ks.join(","));
function inc(x: T): number {
  return x.a + 1;
}
console.log(inc(o));
const p = { b: 5, m() { return "m"; } };
const q: T = { __proto__: p, a: 3 };
console.log(Object.getPrototypeOf(q) === p, (q as any).b, (q as any).m(), q.a);
console.log(Object.prototype.hasOwnProperty.call(q, "b"), "b" in q, "toString" in q);
const qs: string[] = [];
for (const k in q) qs.push(k);
console.log(qs.join(","), Object.keys(q).join(","), JSON.stringify(q));
const s: T = { "__proto__": null, a: 4 };
console.log(Object.getPrototypeOf(s) === null, "toString" in s, s.a);
let w: T = { __proto__: p, a: 5 };
w.a = 6;
console.log(w.a, Object.getPrototypeOf(w) === p);
w = { a: 7 };
console.log(w.a, Object.getPrototypeOf(w) === Object.prototype);
const n: T = { __proto__: 1, a: 8 } as any;
console.log(Object.getPrototypeOf(n) === Object.prototype, Object.keys(n).join(","));
function local(): boolean {
  const z: T = { __proto__: null, a: 9 };
  return Object.getPrototypeOf(z) === null && !("valueOf" in z) && z.a === 9;
}
console.log(local());

// §10.1.11.1 OrdinaryOwnPropertyKeys: integer-index keys first in
// ascending order, then string keys in creation order. A typed object
// whose layout declares its integer-named members after string ones
// enumerates them first on every surface.
type T = { b: string; "10": number; a: boolean; 2: string };
const t: T = { b: "x", "10": 10, a: true, 2: "two" };
console.log(Object.keys(t).join("|"));
console.log(Object.getOwnPropertyNames(t).join("|"));
console.log(Reflect.ownKeys(t).join("|"));
console.log(JSON.stringify(t));
console.log(JSON.stringify(t, null, 2));
console.log(Object.entries(t).map(([k, v]) => k + "=" + v).join("|"));
const seen: string[] = [];
for (const k in t) seen.push(k);
console.log(seen.join("|"));
console.log(t);

interface I { z: number; 3: number }
const i: I = { z: 1, 3: 2 };
console.log(JSON.stringify(i), Object.keys(i).join("|"));
console.log(Object.values(i).join("|"));

function f(p: { q: number; 7: number }): string {
  return Object.keys(p).join("|") + " " + JSON.stringify(p);
}
console.log(f({ q: 1, 7: 2 }));

const o = { a: 1, 1: false };
console.log(Object.keys(o).join("|"), JSON.stringify(o));
const m = { m1: 1, 3: 3 };
console.log(JSON.stringify(m), JSON.stringify(m, null, 1));
const nested = { outer: { y: 1, 5: 2 }, 9: [1] };
console.log(JSON.stringify(nested));

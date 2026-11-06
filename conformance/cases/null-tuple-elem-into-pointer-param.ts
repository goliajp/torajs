// an element of a `null` / `undefined` tuple or array reaches a
// pointer parameter as null / undefined, by index, spread or ternary
function g(f?: (() => number) | null): string {
  return f === null ? "null" : f === undefined ? "undef" : "fn" + f();
}
function h(f?: number[] | null): string {
  return f === null ? "null" : f === undefined ? "undef" : "a" + f.length;
}
const t: [null] = [null];
const u: [undefined] = [undefined];
console.log(g(...t), g(...u), g(t[0]), g(u[0]));
console.log(h(...t), h(...u), h(t[0]), h(u[0]));
const ns: null[] = [null, null];
console.log(g(ns[1]), h(ns[0]), ns.length, JSON.stringify(ns));
const k = process.argv.length > 99;
const v = k ? (() => 1) : t[0];
console.log(g(v), g(k ? (() => 2) : u[0]), g(!k ? (() => 2) : t[0]));
const w = t[0];
console.log(g(w), h(w), w === null, typeof w);
class Box { v = 5 }
const o = k ? new Box() : t[0];
console.log(o === null, o === null ? "none" : o.v);
const p = !k ? new Box() : t[0];
console.log(p === null ? "none" : p.v);

// sec B.3.1: only the non-computed `__proto__: v` / `"__proto__": v`
// PropertyDefinition sets [[Prototype]], and only when v is an object
// or null; a computed `["__proto__"]` key and the shorthand
// `{ __proto__ }` define an ordinary own property
const o = { __proto__: null, a: 1 };
console.log(Object.getPrototypeOf(o) === null, "toString" in o, typeof (o as any).toString);
console.log(typeof (o as any).hasOwnProperty, Object.keys(o).join(","), JSON.stringify(o));
const ks: string[] = [];
for (const k in o) ks.push(k);
console.log(ks.join(","), o.a);
const p = { g: 2, hi() { return "hi"; } };
const q = { __proto__: p, a: 1 };
console.log(Object.getPrototypeOf(q) === p, (q as any).g, (q as any).hi(), q.hasOwnProperty("g"));
const r = { "__proto__": null, a: 1 };
console.log(Object.getPrototypeOf(r) === null, Object.keys(r).join(","));
const c = { ["__proto__"]: null, a: 1 };
console.log(Object.getPrototypeOf(c) === Object.prototype, Object.keys(c).join(","), JSON.stringify(c));
const __proto__ = { z: 1 };
const sh = { __proto__, a: 1 };
console.log(Object.getPrototypeOf(sh) === Object.prototype, Object.keys(sh).join(","), JSON.stringify(sh));
const v1 = { __proto__: 1, a: 2 } as any;
const v2 = { __proto__: "s", a: 2 } as any;
const v3 = { __proto__: undefined, a: 2 } as any;
console.log(Object.getPrototypeOf(v1) === Object.prototype, Object.keys(v1).join(","));
console.log(Object.getPrototypeOf(v2) === Object.prototype, Object.getPrototypeOf(v3) === Object.prototype);

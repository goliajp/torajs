// an `as` out of `any` into a heap face changes no value: an
// `undefined` stays undefined, a `null` stays null
class Foo {
  v = 1;
}
const far = process.argv.length > 100;
const u: any = undefined;
const n: any = null;
const c = u as Map<string, number>;
console.log(c === undefined, typeof c, c ?? "dflt", c == null);
const d = n as Map<string, number>;
console.log(d === null, d === undefined, typeof d);
const s = u as Set<number>;
console.log(s === undefined, typeof s);
const dt = u as Date;
console.log(dt === undefined, typeof dt);
const r = u as RegExp;
console.log(r === undefined, typeof r, String(r));
const p = u as Promise<number>;
console.log(p === undefined, typeof p);
const w = u as WeakMap<object, number>;
console.log(w === undefined, typeof w);
const a = u as number[];
console.log(a === undefined, typeof a);
const f = u as Foo;
console.log(f === undefined, typeof f);
const m = new Map<string, number>([["k", 7]]);
const e = (far ? m : undefined) as Map<string, number>;
console.log(e === undefined, typeof e);
const box: any = m;
const back = box as Map<string, number>;
console.log(back.get("k"), back.size, back === m);
try {
  (u as Map<string, number>).get("a");
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}
try {
  (n as Set<number>).has(1);
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}

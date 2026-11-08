// an array re-parented through each of the three faces reads its
// holes, out-of-range indices and named keys from the new parent

const p: any = { 1: "q1", 5: "q5", tag: "p" };

const e: any[] = [1, , 3];
Object.setPrototypeOf(e, p);
const ea: any = e;
let i = 5;
console.log(e[1], 1 in e, ea[5], ea[i], 5 in e, ea[7], 7 in e);
console.log(ea.tag, "tag" in e, Object.getPrototypeOf(e) === p);
console.log(Array.isArray(e), e.length, Object.keys(e).join(","));
console.log(JSON.stringify(e));

const f: any[] = [, "own"];
console.log(Reflect.setPrototypeOf(f, p), f[0], f[1], Object.getPrototypeOf(f) === p);

const g: any[] = [0, , 2];
g.__proto__ = p;
console.log(g[1], Object.getPrototypeOf(g) === p);

// a getter on the new parent sees the array as its receiver
const q: any = {};
Object.defineProperty(q, "1", {
  get(this: any) {
    return "len=" + this.length;
  },
});
const h: any[] = [7, , 9, 10];
Object.setPrototypeOf(h, q);
console.log(h[1], Array.prototype.indexOf.call(h, "len=4"));

// forEach visits the index the parent supplies
const seen: string[] = [];
Array.prototype.forEach.call(e, (v: any, i: number) => seen.push(i + ":" + v));
console.log(seen.join(" "));

// null ends the chain
const n: any[] = [, 2];
Object.setPrototypeOf(n, null);
console.log(n[0], 0 in n, Object.getPrototypeOf(n), "tag" in n, (n as any).tag);

// back to Array.prototype
Object.setPrototypeOf(n, Array.prototype);
console.log(Object.getPrototypeOf(n) === Array.prototype);

// another array as the parent
const base: any[] = ["b0", "b1", "b2"];
const k: any[] = [, , "k2"];
Object.setPrototypeOf(k, base);
console.log(k[0], k[1], k[2], 0 in k);
const keys: string[] = [];
for (const key in k) keys.push(key);
console.log(keys.join(","));

// a cycle through two arrays is refused
try {
  Object.setPrototypeOf(base, k);
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}
console.log(Reflect.setPrototypeOf(base, k));

// a frozen array refuses a different parent
const z: any[] = Object.freeze([1, 2]) as any;
console.log(Reflect.setPrototypeOf(z, p), Object.getPrototypeOf(z) === Array.prototype);

// for-in walks the new parent; own keys shadow it
const fk: string[] = [];
for (const key in e) fk.push(key);
console.log(fk.join(","), (e as any).__proto__ === p, Reflect.getPrototypeOf(e) === p);

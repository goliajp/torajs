// An any[] minted with holes (new Array(n)), or written by index, hands
// itself to user code: a read of a hole finds an accessor on the
// prototype and runs it with the array as receiver, and that accessor
// may grow or shrink the array. Every read after it, in the same loop,
// must see the length, slots and flags the accessor left.
let mode = "grow";
Object.defineProperty(Array.prototype, 1, {
  get(this: any[]) {
    if (mode === "grow" && this.length === 4) this.push(100, 200);
    if (mode === "shrink" && this.length > 3) this.length = 3;
    return "g" + this.length;
  },
  configurable: true,
});

const n = parseInt("4", 10);
const a: any[] = new Array(n);
for (let j = 0; j < n; j += 2) a[j] = j + 1;
let s = "";
for (let i = 0; i < a.length; i++) s += String(a[i]) + ",";
console.log("grow through a hole", s, a.length);
mode = "shrink";
let t: any = 0;
for (let r = 0; r < 3; r++) {
  for (let i = 0; i < a.length; i++) {
    const v = a[i];
    t = t + (typeof v === "number" ? v : String(v).length);
  }
}
console.log("shrink through a hole", t, a.length);
delete (Array.prototype as any)[1];

// the same array filled through index writes, then read in a loop whose
// slow arm runs user code that empties a slot again
const b: any[] = new Array(5);
for (let j = 0; j < 5; j++) b[j] = j * 2;
const hooks: any = {
  valueOf() {
    delete b[3];
    b.push(7);
    return 1;
  },
};
let u: any = 0;
for (let i = 0; i < 12; i++) {
  const v = b[i % b.length];
  u = u + (v === undefined ? "u" : v);
  if (i === 4) u = u + hooks;
}
console.log("refill and empty", u, b.length, 3 in b);

// written past its end by index: the grow keeps the gap as holes
const c: any[] = [];
for (let j = 0; j < n + 2; j += 2) c[j] = j;
let w = "";
let x: any = 0;
for (let i = 0; i < c.length; i++) {
  w += String(c[i]) + ";";
  x = x + (c[i] === undefined ? 0 : c[i]);
}
console.log("written past the end", w, c.length, x);

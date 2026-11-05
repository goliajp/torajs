// Element reads of a new Array(n) array in a loop, while code the loop
// calls changes the array through another name: a closure holding it,
// a function handed it, an object field holding it. The header words
// the loop reads (length, flags, data pointer) may change at each such
// call, so every read after it must see the array as it is now: a slot
// deleted or refilled, a length cut or grown, storage moved by growth,
// the array made sparse by a far write.
const argc = process.argv.length;
const n = 6 + (argc > 99 ? 1 : 0);

const a: any[] = new Array(n);
for (let j = 0; j < n; j++) a[j] = j + 0.5;
const cut = () => {
  a.length = 3;
};
const grow = () => {
  for (let j = 0; j < 40; j++) a.push(j);
};
let s1 = "";
for (let i = 0; i < 12; i++) {
  s1 += String(a[i % n]) + ",";
  if (i === 2) cut();
  if (i === 7) grow();
}
console.log("closure", s1, a.length);

function poke(arr: any[], k: number): void {
  if (k === 1) delete arr[2];
  if (k === 3) arr[2] = "again";
  if (k === 5) arr.shift();
  if (k === 7) arr.unshift("head");
}
const b: any[] = new Array(n);
for (let j = 0; j < n; j++) b[j] = j * 3;
let s2 = "";
let t2: any = 0;
for (let i = 0; i < 10; i++) {
  const x = b[i % n];
  s2 += String(x) + ";";
  if (typeof x === "number") t2 = t2 + x;
  poke(b, i);
}
console.log("handed", s2, t2, b.length);

const holder = { arr: new Array(n) as any[] };
for (let j = 0; j < n; j++) holder.arr[j] = "v" + j;
const c = holder.arr;
let s3 = "";
for (let i = 0; i < 9; i++) {
  s3 += String(c[i % n]) + "|";
  if (i === 1) holder.arr[4] = 44;
  if (i === 3) holder.arr[5000] = "far";
  if (i === 5) holder.arr.length = 2;
}
console.log("field", s3, c.length, c[5000], 5000 in c);

const d: any[] = new Array(n);
for (let j = 0; j < n; j++) d[j] = j;
const keep: any[][] = [];
let t4: any = 0;
for (let i = 0; i < 3 * n; i++) {
  t4 = t4 + d[i % n];
  if (i === n) {
    keep.push(d);
    keep[0].fill(1);
  }
  if (i === 2 * n) keep[0].reverse();
}
console.log("stored", t4, d.join(","));

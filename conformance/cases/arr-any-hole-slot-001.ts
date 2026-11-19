// Holes left by a length grow and by a past-the-end write on an `any[]`:
// absent to `in` / hasOwnProperty / enumeration / callbacks, read as
// undefined, and a stored undefined stays a present index.
const a: any[] = [];
a.length = 3;
a[1] = undefined;
console.log(0 in a, 1 in a, a.hasOwnProperty(0), a.hasOwnProperty(1));
console.log(a[0] === undefined, a[1] === undefined, a.length);
let s = "";
a.forEach((_v, i) => {
  s += i;
});
console.log(s);
const m = a.map((x: any) => x);
console.log(m.length, 0 in m, 1 in m);
let k = "";
for (const i in a) k += i;
console.log(k);
let n = 0;
for (const _v of a) n++;
console.log(n);
console.log(Object.keys(a).join(), JSON.stringify(a));

const b: any[] = [1];
b[3] = 4;
console.log(b.length, 1 in b, Object.keys(b).join(), JSON.stringify(b));
console.log(b.indexOf(undefined), b.includes(undefined), b.filter(() => true).length);
console.log(b.findIndex((v: any) => v === undefined));
b[1] = "x";
console.log(1 in b, 2 in b, b.join("|"));

// a hole read in a loop, the shape the element read gate serves
const pool = 64;
const c: any[] = [];
c.length = pool;
for (let i = 0; i < pool; i += 3) c[i] = i;
let sum = 0;
let miss = 0;
for (let r = 0; r < 4; r++) {
  for (let i = 0; i < pool; i++) {
    const v = c[i];
    if (v === undefined) miss++;
    else sum += v;
  }
}
console.log(sum, miss, Object.keys(c).length);

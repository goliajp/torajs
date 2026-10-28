// A number[] hole or a read past the end pushed or stored into an
// any[] element is `undefined` there, not NaN.
const a: number[] = [1];
a[2] = 4;
const b: any[] = [];
for (const v of a) b.push(v);
console.log(b, typeof b[1]);
const c: any[] = [];
for (let i = 0; i < a.length + 1; i++) c.push(a[i]);
console.log(c, c[3] === undefined);
const d: any[] = [0, 0];
d[0] = a[1];
d[1] = a[0];
console.log(d);
const e: any[] = [];
e.unshift(a[7]);
console.log(e, e.length);
const n: number[] = [2.5];
const f: any[] = [];
f.push(n[0], n[1]);
console.log(f);

// an array of numbers that takes an `any` element and then flows out
// through a `number[]` return, a `number[]` field, a `number[]`
// parameter binding and a typed copy: every reader sees the value given
function mk(v: any): number[] {
  const a = [1];
  a.push(v);
  return a;
}
console.log(mk("s")[1], typeof mk("s")[1], mk(null)[1]);
class Holder {
  xs: number[] = [];
}
const h = new Holder();
const sv: any = "s";
const b = [1];
b.push(sv);
h.xs = b;
console.log(h.xs[1], typeof h.xs[1], h.xs.length);
function rebind(p: number[]) {
  const c = [1];
  c.push(sv);
  p = c;
  return p[1] + ":" + typeof p[1];
}
console.log(rebind([0]));
const d = [1, 2];
d.push("x" as any);
const t: number[] = d.slice(0);
console.log(t.length, t[2], typeof t[2]);
const xs: any[] = ["a", null];
const e = [1, 2, 3];
e.splice(1, 1, ...xs);
console.log(e.join(","), typeof e[1], e[2]);
const f = [1, 2];
f.push(...xs);
console.log(f.join(","), typeof f[2], f[3]);

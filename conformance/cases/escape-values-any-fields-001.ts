// Object.values over a struct every field of which is `any`: the
// result is an any[] whose elements read back, also after a values
// array is released.
const x: any = { name: "x" };
const y: any = 5;
const o = { a: x, b: y, c: "s" as any };
const vs = Object.values(o);
console.log(vs.length, vs[0].name, vs[1], vs[2]);
const ws: any[] = Object.values({ p: x, q: [1, 2] as any });
console.log(ws[0].name, ws[1][1]);
{
  const t = Object.values(o);
  console.log(t[0].name);
}
console.log(o.a.name, x.name);

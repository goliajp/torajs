// The array Object.values builds off a struct owns its elements: once
// it is released, the struct's own fields still hold live values.

class C {
  constructor(public n: number) {}
  m(x: number) {
    return this.n + x;
  }
}

const o = { a: new C(1), b: new C(2) };
{
  const t = Object.values(o);
  console.log(t.length);
}
const w: any = o.a;
console.log(w.m(5), o.b.m(1));

for (const v of Object.values(o)) {
  console.log(v.n);
}
const w2: any = o.b;
console.log(w2.m(10));

const lits = { a: { v: 1 }, b: { v: 2 } };
for (let i = 0; i < 3; i++) {
  const t = Object.values(lits);
  console.log(t[0].v + t[1].v);
}
const lw: any = lits.a;
console.log(lw.v, Object.keys(lw).join(","));

const s = "ab".repeat(3);
const strs = { a: s + "x", b: s + "y" };
for (let i = 0; i < 3; i++) {
  console.log(Object.values(strs).join("-"));
}
console.log(strs.a, strs.b);

const arrs = { a: [1, 2], b: [3, 4] };
for (let i = 0; i < 3; i++) {
  const t = Object.values(arrs);
  console.log(t[0][1] + t[1][0]);
}
arrs.a.push(9);
console.log(arrs.a.join(","), arrs.b.join(","));

function inner(): number {
  const local = { a: new C(7), b: new C(8) };
  const vs = Object.values(local);
  const x: any = local.a;
  return x.m(vs.length);
}
console.log(inner());

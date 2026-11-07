// Class instances read back through Object.values / Object.entries /
// spread keep their methods when a call goes through `any`.

class C {
  constructor(public n: number) {}
  m(x: number) {
    return this.n + x;
  }
  s(t: string) {
    return t + this.n;
  }
}
class D extends C {
  m(x: number) {
    return this.n * x;
  }
}

const o = { a: new C(1), b: new C(2) };
for (const v of Object.values(o)) {
  const w: any = v;
  console.log(w.m(10), w.s("x"));
}
const arr: any[] = Object.values(o);
console.log(arr[0].m(5), arr.length);

for (const [k, v] of Object.entries(o)) {
  const w: any = v;
  console.log(k, w.m(10));
}
const es: any[] = Object.entries(o);
console.log(es[1][0], es[1][1].m(7));

const r: Record<string, C> = {};
r["x"] = new C(3);
r["y"] = new C(4);
for (const v of Object.values(r)) {
  const w: any = v;
  console.log(w.m(1));
}
const rs: any[] = Object.values(r);
console.log(rs[1].m(2));

const xs = [new C(5), new C(6)];
const ys: any[] = [...xs];
console.log(ys[0].m(1));
const zs = [...Object.values(o)];
const z: any = zs[1];
console.log(z.m(2));

const mixed = { a: new C(3), b: new D(4) };
for (const v of Object.values(mixed)) {
  const w: any = v;
  console.log(w.m(10));
}

function inner(): number {
  const local = { a: new C(1), b: new C(2) };
  const vs = Object.values(local);
  const w: any = vs[0];
  return w.m(100);
}
console.log(inner());

const vs = Object.values(o);
vs.forEach((v) => {
  const w: any = v;
  console.log(w.m(3));
});
console.log(vs.map((v) => (v as any).m(4)).join(","));

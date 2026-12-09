class H { n: string = "init" }
class Z { "0": string = "init" }
function len(f: () => number): string {
  try { return String(f()); } catch (e) { return "TE " + String(e instanceof TypeError); }
}
const k: any = JSON.parse('"n"');
const a = new H();
a[k] = JSON.parse("null");
console.log(len(() => a.n.length), a.n === null, typeof a.n, a.n);
const ks: string = ["m"][0];
const b: { m: string } = { m: "init" };
b[ks] = JSON.parse("null");
console.log(len(() => b.m.length), b.m === null, typeof b.m);
const c = new H();
(c as any)[k] = JSON.parse("null");
console.log(len(() => c.n.length), typeof c.n);
const i: number = JSON.parse("0");
const z = new Z();
z[i] = JSON.parse("null");
console.log(len(() => z[0].length));
function setU(w: any): H { const o = new H(); o[k] = w; return o }
const u = setU(undefined);
console.log(typeof u.n, len(() => u.n.length));
const d = new H();
(d as any).n = JSON.parse("null");
console.log(len(() => d.n.length));
const e = new H();
const nul: any = JSON.parse("null");
e["n"] = nul;
console.log(len(() => e.n.length));
const g = new H();
g[k] = JSON.parse('"abc"');
console.log(g.n.length, g.n, new H().n.length);

// Object.values over a literal one field of which is an expando
// literal a function returns and another an any: every value is there.
function expando(k: number) {
  const e = { k };
  (e as any).tag = "x";
  return e;
}
const h = { b: expando(4), c: { name: "a" } as any };
const vs: any[] = Object.values(h);
console.log(vs.length, vs[0].k, vs[0].tag, vs[1].name);

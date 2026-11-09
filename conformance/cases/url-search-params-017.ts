// toString and @@iterator written under a key computed at run time:
// the init reads what the instance's @@iterator yields
const k = "to" + "String";
const p = new URLSearchParams("a=1&b=2");
const o: any = p;
o[k] = function (): string {
  return "zz=1";
};
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("zz"), c.size);
(Object.getPrototypeOf(p) as any)[k] = function (): string {
  return "zz=2";
};
const d = new URLSearchParams(new URLSearchParams("m=3"));
console.log(d.get("m"), d.get("zz"), d.size);
const s = Symbol.iterator;
const q = new URLSearchParams("a=1");
(q as any)[s] = function* () {
  yield ["x", "4"];
};
const e = new URLSearchParams(q);
console.log(e.get("a"), e.get("x"), e.size);

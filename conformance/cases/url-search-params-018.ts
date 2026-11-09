// a member defined on `this` of a function called with an instance:
// the init reads what the instance's @@iterator yields
function own(this: any, key: string | symbol, value: any): void {
  Object.defineProperty(this, key, { value });
}
const p = new URLSearchParams("a=1&b=2");
own.call(p, "toString", function (): string {
  return "zz=1";
});
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("zz"), c.size);
const q = new URLSearchParams("a=1&b=2");
own.call(q, Symbol.iterator, function* () {
  yield ["x", "2"];
});
const d = new URLSearchParams(q);
console.log(d.get("a"), d.get("x"), d.size);

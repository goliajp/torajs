// an instance reparented through `__proto__`, and the prototype written
// through Reflect.set: the init reads what the instance's @@iterator yields
const p = new URLSearchParams("a=1&b=2");
(p as any).__proto__ = {
  *[Symbol.iterator]() {
    yield ["x", "1"];
  },
};
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("x"), c.size);
const q = new URLSearchParams("a=1&b=2");
Reflect.set(Object.getPrototypeOf(q), "toString", function (): string {
  return "zz=2";
});
const d = new URLSearchParams(q);
console.log(d.get("a"), d.get("zz"), d.size);
Reflect.set(Object.getPrototypeOf(q), Symbol.iterator, function () {
  return [["y", "3"]][Symbol.iterator]();
});
const e = new URLSearchParams(q);
console.log(e.get("a"), e.get("y"), e.size);

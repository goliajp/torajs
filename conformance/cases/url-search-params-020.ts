// @@iterator reached through a binding of Symbol.iterator, on an
// instance and on the prototype: the init reads what it yields
const s = Symbol.iterator;
const p = new URLSearchParams("a=1&b=2");
(p as any)[s] = function* () {
  yield ["x", "1"];
};
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("x"), c.size);
const plain = new URLSearchParams("m=2&n=3");
console.log(new URLSearchParams(plain).toString());
const proto: any = Object.getPrototypeOf(plain);
const own = proto[s];
proto[s] = function* (this: URLSearchParams) {
  yield ["y", "4"];
};
const d = new URLSearchParams(plain);
console.log(d.get("m"), d.get("y"), d.size);
proto[s] = own;
console.log(new URLSearchParams(plain).toString());

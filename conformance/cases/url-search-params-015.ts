// URLSearchParams.prototype[Symbol.iterator] replaced: the init reads what it yields
const p = new URLSearchParams("a=1&b=2");
(URLSearchParams.prototype as any)[Symbol.iterator] = function* () {
  yield ["x", "9"];
};
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("x"), c.size);

// an instance's own Symbol.iterator is what the init reads
const p: any = new URLSearchParams("a=1&b=2");
p[Symbol.iterator] = function* () {
  yield ["x", "9"];
};
const c = new URLSearchParams(p as URLSearchParams);
console.log(c.get("a"), c.get("x"), c.size);

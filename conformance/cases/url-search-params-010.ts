// another URLSearchParams as the init is read through its iterator, not its toString
class Z extends URLSearchParams {
  toString(): string {
    return "zz";
  }
}
const z = new Z("a=1&b=x y");
console.log(z.toString());
console.log(new URLSearchParams(z).toString());
console.log(new Z(z).get("b"), new Z(z).size);
class I extends URLSearchParams {
  *[Symbol.iterator](): Generator<[string, string]> {
    yield ["x", "9"];
    yield ["y", "8"];
  }
}
const it = new I("a=1");
console.log(it.toString(), it.get("a"));
console.log(new URLSearchParams(it).toString());
console.log(new URLSearchParams(new URLSearchParams("m=1&m=2")).toString());

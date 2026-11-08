// a subclass instance handed on as a URLSearchParams: the init reads what
// its @@iterator yields, whatever its toString answers
class Named extends URLSearchParams {
  toString(): string {
    return "zz=1";
  }
}
class Listed extends URLSearchParams {
  *[Symbol.iterator](): Generator<[string, string]> {
    yield ["x", "2"];
  }
}
class Plain extends URLSearchParams {}
function copy(p: URLSearchParams): URLSearchParams {
  return new URLSearchParams(p);
}
const a = copy(new Named("a=1&b=2"));
console.log(a.get("a"), a.get("zz"), a.size);
const b = copy(new Listed("a=1&b=2"));
console.log(b.get("a"), b.get("x"), b.size);
console.log(copy(new Plain("m=3&n=4")).toString());
console.log(copy(new URLSearchParams("k=5")).toString());

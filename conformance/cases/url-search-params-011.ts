// a subclass constructor spreading its arguments into super
class M extends URLSearchParams {
  constructor(...a: any[]) {
    super(...a);
  }
}
console.log(new M({ a: "1", b: "x y" }).toString());
console.log(new M([["c", "3"], ["d", "4"]]).toString());
console.log(new M("?e=5&f").toString());
console.log(new M().toString() === "");
console.log(new M(new URLSearchParams("g=7")).toString());
const m = new M("k=v");
m.append("w", "1");
console.log(m.toString(), m.size, m instanceof M, m instanceof URLSearchParams);

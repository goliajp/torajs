// A class whose members include computed keys keeps answering its own
// methods while another class's prototype is written to: the class's
// own definitions are not a change.
const k = "x";
class D {
  ["m" + k]() {
    return "mx";
  }
  plain() {
    return "p";
  }
  static [k + "s"]() {
    return "sx";
  }
}
class E {
  plain() {
    return "e";
  }
}
const d = new D();
const e = new E();
console.log((d as any).mx(), d.plain(), (D as any).xs(), e.plain());
(E.prototype as any).plain = () => "e2";
console.log((d as any).mx(), d.plain(), e.plain());

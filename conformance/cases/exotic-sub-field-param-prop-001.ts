// A constructor parameter property comes first among the fields.
class M extends Map<number, number> {
  y = 2;
  constructor(public x: number) {
    super();
    console.log("body", Object.keys(this).join(","));
  }
}
const m = new M(7);
console.log(Object.keys(m).join(","), m.x, m.y);

class S extends Set<string> {
  z = "z";
  constructor(readonly first: string, public second: number) {
    super([first]);
  }
}
const s = new S("a", 3);
console.log(Object.keys(s).join(","), s.first, s.second, s.z, s.has("a"));

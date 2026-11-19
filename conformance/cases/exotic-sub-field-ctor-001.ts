// An explicit constructor: the fields are defined right after super()
// returns, and the constructor body sees and changes them.
class M extends Map<string, number> {
  count = 0;
  seen: string;
  constructor(entries: [string, number][]) {
    console.log("before super");
    super(entries);
    console.log("after super", this.count, this.size, Object.keys(this).join(","));
    this.count = this.size * 10;
    this.seen = "yes";
  }
}
const m = new M([["a", 1], ["b", 2]]);
console.log(m.count, m.seen, m.size, Object.keys(m).join(","));

class A extends Array<number> {
  total = 0;
  constructor(...xs: number[]) {
    super(...xs);
    for (const x of this) this.total += x;
  }
}
const a = new A(1, 2, 3);
console.log(a.length, a.total);

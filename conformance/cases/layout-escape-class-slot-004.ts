// A literal given an expando property reaches a slot typed H through
// an assertion: the slot reads its fields, and the expando stays.
class H {
  n: number;
  s: string;
  constructor(n: number, s: string) {
    this.n = n;
    this.s = s;
  }
  twice(): number {
    return this.n * 2;
  }
}
const e = { n: 7, s: "e" };
(e as any).tag = "t";
const p4 = { h: e };
const b4: { h: H } = p4 as any;
console.log(b4.h.n, b4.h.s, (b4.h as any).tag, b4.h === e);
b4.h.s = "f";
console.log(e.s, e.n);

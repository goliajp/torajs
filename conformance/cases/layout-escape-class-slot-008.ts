// A slot typed H inside an interface takes values through any: a plain
// object and an instance of L, an unrelated class with members of the
// same names, by an any field, and the plain object by a whole any
// cast too. The slot reads each value's own fields and calls its own
// method; a write lands on the value itself.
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
class L {
  n: number;
  s: string;
  constructor(n: number, s: string) {
    this.n = n;
    this.s = s;
  }
  twice(): number {
    return this.n * 3;
  }
}
interface P {
  h: H;
}
function show(p: P): string {
  return p.h.n + " " + p.h.s;
}
const plain: any = { n: 6, s: "o" };
const other: any = new L(5, "l");
const pp = { h: plain };
const b1: P = pp;
console.log(show(b1), b1.h === plain);
b1.h.s = "p";
console.log(plain.s, show(b1));
const po = { h: other };
const b2: P = po;
console.log(show(b2), b2.h.twice(), b2.h === other);
b2.h.n = 9;
console.log(other.n, b2.h.twice());
const b4: P = { h: plain } as any;
console.log(show(b4), b4.h === plain);
console.log(show({ h: new H(3, "z") }), new H(3, "z").twice());

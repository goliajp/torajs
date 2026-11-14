// A slot typed H inside a type alias takes values through any: a plain
// object and an instance of L, an unrelated class with members of the
// same names, by an any field, and the plain object by a whole any
// cast too, the alias also nested in another object type. The slot
// reads each value's own fields and calls its own method; a write lands
// on the value itself.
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
type R = { h: H };
type O = { o: R };
function show(r: R): string {
  return r.h.n + " " + r.h.s;
}
const plain: any = { n: 6, s: "o" };
const other: any = new L(5, "l");
const b1: R = { h: plain };
console.log(show(b1), b1.h === plain);
const p2 = { h: other };
const b2: R = p2;
console.log(show(b2), b2.h.twice(), b2.h === other);
b2.h.n = 7;
console.log(other.n, b2.h.twice());
const b3: R = { h: plain } as any;
b3.h.n = 8;
console.log(plain.n, show(b3), b3.h === plain);
const b4: O = { o: p2 };
console.log(show(b4.o), b4.o.h.twice());
const b5: O = { o: { h: plain } } as any;
console.log(show(b5.o), b5.o.h === plain);
console.log(show({ h: new H(2, "y") }), new H(2, "y").twice());

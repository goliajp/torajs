// An instance of L, an unrelated class with members of the same
// names, reaches a slot typed H through an any field: the call runs
// L's own method, and a write lands on the instance itself.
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
const a2: any = new L(5, "l");
const p2 = { h: a2 };
const b2: { h: H } = p2;
console.log(b2.h.n, b2.h.s, b2.h.twice(), b2.h === a2);
b2.h.n = 10;
console.log(a2.n, b2.h.twice());
console.log(new H(1, "x").twice());

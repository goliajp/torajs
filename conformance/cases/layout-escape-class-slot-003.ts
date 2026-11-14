// A plain object with the fields of H reaches a slot typed H through
// an any field: the slot reads the object's own fields, and a write
// lands on the object itself.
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
const a3: any = { n: 6, s: "o" };
const p3 = { h: a3 };
const b3: { h: H } = p3;
console.log(b3.h.n, b3.h.s, b3.h === a3);
b3.h.n = 11;
console.log(a3.n, b3.h.n);
console.log(new H(2, "y").twice());

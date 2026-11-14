// An instance of H reaches a slot typed H inside an object type
// through an any field: read, call and write through the slot.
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
const a1: any = new H(4, "h");
const p1 = { h: a1 };
const b1: { h: H } = p1;
console.log(b1.h.n, b1.h.s, b1.h.twice(), b1.h === a1);
b1.h.n = 9;
console.log(a1.n, b1.h.twice());

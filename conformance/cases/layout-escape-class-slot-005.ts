// An object holding none of the fields of H reaches a slot typed H
// through an any field: a missing field reads undefined, and a write
// adds it to the object itself.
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
const a5: any = { z: 1 };
const p5 = { h: a5 };
const b5: { h: H } = p5;
console.log(b5.h.n, b5.h.s, b5.h === a5);
b5.h.n = 42;
console.log(a5.z, a5.n, b5.h.n);

// Instances of H and of L, an object of no class, and one missing the
// fields reach a parameter typed { h: H } through an any field.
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
function readH(o: { h: H }): number {
  return o.h.n;
}
function callH(o: { h: H }): number {
  return o.h.twice();
}
const a1: any = new H(4, "h");
const a2: any = new L(5, "l");
const a3: any = { n: 6, s: "o" };
const a5: any = { z: 1 };
const p1 = { h: a1 };
const p2 = { h: a2 };
const p3 = { h: a3 };
const p5 = { h: a5 };
console.log(readH(p1), readH(p2), readH(p3), callH(p1), callH(p2));
a5.n = 42;
console.log(readH(p5));

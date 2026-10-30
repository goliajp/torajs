// A `=> void` class field initialized (or assigned) with a
// value-returning function: the field takes it and its calls drop the
// result.
class C {
  cb: (x: number) => void = (x) => [x, x];
  log: (s: string) => void = (s) => s.length;
  side: (x: number) => void = (x) => { console.log("side", x); };
}
const c = new C();
c.cb(3);
c.log("abc");
c.side(4);
c.cb = (x) => x * 2;
c.cb(5);
c.side = (x) => { console.log("reset", x); return x + 1; };
c.side(6);
class D {
  n = 0;
  bump: () => void = () => ++this.n;
}
const d = new D();
d.bump();
d.bump();
console.log("n", d.n);
function plain(x: number): number[] { return [x]; }
class P { f: (x: number) => void; constructor() { this.f = plain; } }
new P().f(7);
console.log("done");

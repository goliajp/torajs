// A field instantiating its own class with a larger argument: each
// layer is a new instantiation, laid out only when the program names it.
class L<T> { v: T; next: L<T[]> | null;
  constructor(v: T) { this.v = v; this.next = null; }
  grow(): L<T[]> { const n = new L<T[]>([this.v]); n.next = null; this.next = n; return n; } }
class Unused<T> { v: T; next: Unused<T[]> | null; constructor(v: T) { this.v = v; this.next = null; } }
const a = new L<number>(1);
console.log(a.v, a.next === null);
const b = a.grow();
console.log(b.v[0], a.next!.v.length);
const c = b.grow();
console.log(c.v[0][0], c.v.length, c.next === null);
const f = new L<number>(0.5).grow();
console.log(f.v[0], f.v[0] * 2);

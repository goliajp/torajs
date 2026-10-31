// Grown instantiations of two element types side by side, next to an
// empty class and an empty object literal, whose layouts are empty too.
class Empty {}
class L<T> { v: T; next: L<T[]> | null;
  constructor(v: T) { this.v = v; this.next = null; } }
function grow<T>(l: L<T>): L<T[]> { const n = new L<T[]>([l.v]); l.next = n; return n; }
const e = new Empty();
const o = {};
const s = new L<string>("s");
const n = new L<number>(2);
const sg = grow(s);
const ng = grow(n);
console.log(sg.v[0], ng.v[0] + 1, sg.v.length, ng.v.length);
console.log(e instanceof Empty, Object.keys(o).length, Object.keys(e).length);
console.log(s.next === sg, n.next === ng);
console.log(s.next);
console.log(ng);

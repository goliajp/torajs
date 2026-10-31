// Functions reading the grown layers' fields come before the code that
// creates those layers: each read sees the layer's own layout.
class L<T> { v: T; next: L<T[]> | null;
  constructor(v: T) { this.v = v; this.next = null; } }
function second(l: L<number>): number { return l.next === null ? -1 : l.next.v[0] + l.next.v.length; }
function third(l: L<number>): string {
  const n = l.next;
  return n === null || n.next === null ? "none" : String(n.next.v[0][0]) + "/" + n.next.v.length;
}
const a = new L<number>(3);
console.log(second(a), third(a));
a.next = new L<number[]>([7, 9]);
console.log(second(a), third(a));
a.next.next = new L<number[][]>([[8], [1, 2]]);
console.log(third(a));

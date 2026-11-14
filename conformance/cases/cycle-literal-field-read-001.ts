// Object literals linked through a field of their own type, where the
// link that closes the ring is read out of another literal's field:
// `a.next = c.next` with `c.next = b` and `b.next = a` makes a ring of
// two, `a.next = b.next` with `b.next = a` makes `a` point at itself.
// Each ring becomes unreachable when its function returns and must be
// reclaimed like any other; a program that leaked them would only
// grow, so the output is the sum alone.
type N = { v: number; next: N | null };
function ring(i: number): number {
  const a: N = { v: i, next: null };
  const b: N = { v: 1, next: a };
  const c: N = { v: 2, next: b };
  a.next = c.next;
  return a.v + b.v + (a.next === b ? 1 : 0);
}
function selfRing(i: number): number {
  const a: N = { v: i, next: null };
  const b: N = { v: 1, next: a };
  a.next = b.next;
  return a.v + b.v + (a.next === a ? 1 : 0);
}
let s = 0;
for (let i = 0; i < 20000; i++) s += ring(i) + selfRing(i);
console.log(s);

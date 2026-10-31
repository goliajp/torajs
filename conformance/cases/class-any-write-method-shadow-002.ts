// A typed method call on a class whose method name an any-lane write
// can shadow: the method is read before the arguments run (§13.3.6.1),
// each argument runs once, and an own property answers in place of
// the method.
class R {
  a = 1;
  sum(x: number, s: string): number {
    return this.a + x + s.length;
  }
}
let calls = 0;
function tick(): number {
  calls++;
  return calls;
}
const r = new R();
const q = new R();
(q as any).sum = (x: number, s: string): number => 100 * x + s.length;
console.log(r.sum(tick(), "ab" + tick()), calls);
console.log(q.sum(tick(), "cd" + tick()), calls);

function setOwn(w: R): number {
  (w as any).sum = (x: number): number => -x;
  return 5;
}
const w = new R();
console.log(w.sum(setOwn(w), "z"));
console.log(w.sum(5, "z"));

const v = new R();
(v as any).sum = 3;
try {
  v.sum(tick(), String(tick()));
} catch (e) {
  console.log(e instanceof TypeError, calls);
}
for (let i = 0; i < 3; i++) {
  console.log(q.sum(i, String(i * 2)), r.sum(i, "k" + i));
}

// An optional call through a function field passes the receiver:
// a method stored in the slot reads `this`, and a missing one answers
// undefined without evaluating the arguments.
const Z = process.argv.length > 99 ? 1 : 0;
function show(tag: string, v: unknown): void {
  console.log(tag, String(v), typeof v, v === undefined, v === null);
}
type T = { x: number; m?(a: number, b: number): number };
let n = 0;
function tick(): number {
  n += 1;
  return n;
}
const hit: T = { x: 1, m(a: number, b: number) { return this.x + a + b; } };
const miss: T = { x: 1 };
const h: T = Z === 0 ? hit : miss;
const q: T = Z === 0 ? miss : hit;
show("hit", h.m?.(tick(), tick()));
console.log("n", n);
show("absent", q.m?.(tick(), tick()));
console.log("n", n);
for (let i = 0; i < 3; i++) {
  const o: T = i % 2 === 0 ? hit : miss;
  show("loop" + i, o.m?.(i, 10));
}
type U = { y: number; f?(): string };
function mk(k: number): U {
  return k === 0 ? { y: 3 } : { y: 3, f() { return "y" + this.y; } };
}
show("temp-hit", mk(Z + 1).f?.());
show("temp-absent", mk(Z).f?.());
class K {
  v = 2;
  cb?: () => number;
}
const a = new K();
show("class-absent", a.cb?.());
a.cb = () => a.v + 5;
show("class-hit", a.cb?.());

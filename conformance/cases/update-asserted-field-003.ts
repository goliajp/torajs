// `(o.s as any)++` on a `string` or `boolean` property of an object that
// also flows into `{ s: string }` positions: the update stores a number
// into the property (§13.4.2.1 - §13.4.5.1), so every view of the same
// object reads the number, and the object keeps its identity.
const o = { s: "5" };
const t: { s: string } = o;
(o.s as any)++;
function f(x: { s: string }) {
  return typeof x.s;
}
console.log(typeof t.s, t === o, f(o));

const p = { s: "1", k: 2 };
const xs: { s: string; k: number }[] = [p];
(p.s as any)++;
xs.push(p);
console.log(xs[0] === p, xs[1] === xs[0], typeof xs[0].s, xs[0].s, xs[1].k);

// an annotated binding, a parameter and a class field
const q: { s: string; b: boolean } = { s: "9", b: false };
--(q.s as any);
(q.b as any)++;
console.log(q.s, typeof q.s, q.b, typeof q.b);
function bump(x: { s: string }): void {
  (x.s as unknown as number)++;
}
const r = { s: "40" };
bump(r);
bump(r);
console.log(r.s, typeof r.s, JSON.stringify(r));
class C {
  s: string;
  constructor() {
    this.s = "x";
  }
  step(): void {
    (this.s as any)++;
  }
}
const c = new C();
c.step();
console.log(c.s, Number.isNaN(c.s));
c.s = "back";
console.log(c.s, c.s.length, typeof c.s);

// `(this.s as any)++` / `(c.b as any)++` on a class's `string` and
// `boolean` fields store a number into the instance (§13.4.2.1): every
// read of that instance, through its class, a subclass or a structural
// view, sees the number. An unrelated class's same-named field and an
// object literal's keep their strings.
class C {
  s: string = "4";
  b: boolean = true;
  step(): void {
    (this.s as any)++;
  }
}
class D {
  s: string = "a";
}
class E {
  s = "x";
  n = 1;
}
class S extends E {}
const c = new C();
const d = new D();
const lit = { s: "lit" };
c.step();
(c.b as any)++;
console.log(c.s, typeof c.s, c.b, typeof c.b);
console.log(d.s.length, d.s + "!", typeof d.s, lit.s.toUpperCase());
const t: { s: string } = c;
console.log(typeof t.s, JSON.stringify(c), Object.values(c));
c.s = "back";
console.log(c.s.length, c.s.toUpperCase());

const e = new E();
(e.s as any)++;
console.log(e.s, Number.isNaN(e.s), e.n + 1);
const sub = new S();
(sub.s as any)--;
const asE: E = sub;
console.log(typeof asE.s, sub.s);

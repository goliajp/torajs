// a class setter lays an object literal value out as its parameter,
// casting its `any` member, on the class and on a subclass
interface P { a: number }
interface W { t: P; k: number }
const v: any = { a: 3 };
class C {
  r = 0;
  set w(x: W) { this.r = x.t.a + x.k }
}
const c = new C();
c.w = { t: v, k: 4 };
console.log(c.r);
class D extends C {}
const d = new D();
d.w = { t: v, k: 5 };
console.log(d.r);
class E {
  r = 0;
  get w(): W { return { t: { a: 0 }, k: 0 } }
  set w(x: W) { this.r = x.t.a * x.k }
}
const e = new E();
const out = (e.w = { t: v, k: 6 });
console.log(e.r, out.k);
class G<T> {
  r = 0;
  set w(x: { t: P; k: T }) { this.r = x.t.a }
}
const g = new G<number>();
g.w = { t: v, k: 1 };
console.log(g.r);

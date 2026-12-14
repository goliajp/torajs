// user-written local name and a default naming the top-level class, in one scope
class Inner { n = 1; }
class Outer<T = Inner> { v!: T; }
function f(): string {
  class Inner { s = "x"; }
  const o: Outer = new Outer();
  o.v = { n: 5 };
  const i: Inner = new Inner();
  const xs: Inner[] = [i, new Inner()];
  const p: Outer<Inner> = new Outer<Inner>();
  p.v = i;
  return o.v.n + ":" + i.s + ":" + xs.length + ":" + p.v.s;
}
console.log(f());

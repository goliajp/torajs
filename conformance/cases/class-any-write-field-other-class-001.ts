// A field an any-lane write leaves holding a string is read through a
// receiver typed as another class: the cell reaches that receiver by a
// structural assignment, a literal held by both class types, a cast and
// a parameter, so the read answers the string whatever class it names.
class A {
  f = 1;
  g = 2;
}
class B {
  f = 2;
}
const a = new A();
(a as any).f = "str";
const b: B = a;
console.log(b.f, typeof b.f);
const c = a as unknown as B;
console.log(c.f, typeof c.f);
function rd(x: B) {
  return x.f;
}
console.log(rd(a), typeof rd(a));

class C {
  h = 1;
}
class D {
  h = 2;
  k = 3;
}
const lit = { h: 1, k: 2 };
const asC: C = lit;
(asC as any).h = "lit";
const asD: D = lit;
console.log(asD.h, typeof asD.h);

// a class whose field no write reaches keeps its number
const d = new D();
console.log(d.h + d.k);

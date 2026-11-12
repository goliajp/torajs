// An `any` argument into a class-typed parameter of a plain function,
// where the body hands the parameter on: a closure capturing it, a
// nested function and an arrow taking it as the class, and assertions
// of it to the class. Each call reads the value's own members, for an
// instance of the class and for an object of no class alike.
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q extends P {
  get(): number {
    return this.v + 40;
  }
}

function captured(x: P): number {
  const g = () => x.get();
  return g();
}
function nested(x: P): number {
  function k(y: P): number {
    return y.get();
  }
  return k(x);
}
function arrow(x: P): number {
  const k = (y: P) => y.get();
  return k(x);
}
function nonNull(a: any): number {
  return (a as P)!.get();
}
function asLocal(a: any): number {
  const q = a as P;
  return q.get();
}
function viaUnknown(a: any): number {
  return (a as unknown as P).get();
}
function viaParam(x: P): number {
  return nonNull(x) + asLocal(x) * 10 + viaUnknown(x) * 100;
}

const real: any = new P();
const sub: any = new Q();
const own: any = { get: () => 9 };
console.log(captured(real), captured(sub), captured(own), captured(new P()));
console.log(nested(real), nested(sub), nested(own), nested(new P()));
console.log(arrow(real), arrow(sub), arrow(own), arrow(new P()));
console.log(nonNull(real), nonNull(sub), nonNull(own));
console.log(asLocal(real), asLocal(sub), asLocal(own));
console.log(viaUnknown(real), viaUnknown(sub), viaUnknown(own));
console.log(viaParam(real), viaParam(own), viaParam(new Q()));

// an own property or a prototype write shadows the method on an
// instance handed over through `any`
const shadowed: any = new P();
shadowed.get = () => 77;
console.log(captured(shadowed), nested(shadowed), arrow(shadowed));
const before = captured(real);
P.prototype.get = function (this: P) {
  return this.v * 1000;
};
console.log(before, captured(real), nested(real), arrow(new P()), captured(sub));

const missing: any = { v: 1 };
try {
  console.log(captured(missing));
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  console.log(nested(missing));
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  console.log(arrow(missing));
} catch (e) {
  console.log(e instanceof TypeError);
}

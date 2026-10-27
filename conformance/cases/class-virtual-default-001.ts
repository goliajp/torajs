// A default is evaluated by the function that is actually called
// (section 10.2.11), so a call through a base-typed receiver binds the
// override's own default, never the static type's.
class C {
  t(x: number = 6): number {
    return x;
  }
}
class D extends C {
  t(x: number = 13): number {
    return x;
  }
}
const b: C = new D();
const c: C = new C();
console.log(b.t(), c.t(), b.t(1), c.t(2));

// an explicit undefined fires the callee's default too
console.log(b.t(undefined), c.t(undefined));

// through the any lane
const a: any = b;
console.log(a.t(), a.t(4), a.t(undefined));

// as a method value
const m = b.t;
console.log(m.call(b), m.call(b, 7));

// over an array of the base type
const xs: C[] = [new C(), new D(), new C()];
for (const x of xs) console.log(x.t());

// a subclass that does not override inherits the base default
class E extends C {}
const e: C = new E();
console.log(e.t(), new E().t());

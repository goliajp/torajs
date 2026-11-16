// super.m() from a subclass method with a local of the same name: the
// default reads the name where the method was written
const tag = "top";
class B { m(a: string = tag) { return a; } }
class D extends B { m(a?: string) { const tag = "inner"; return super.m(); } }
console.log(new D().m());

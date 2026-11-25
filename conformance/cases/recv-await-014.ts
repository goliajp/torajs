// A function declared to return `C` whose body returns a value of any
// kind: the arrow handed to the method of what it returns sees the
// value the method of the object that is there passes it.

class C { m(cb: (n: number) => string): string { return cb(1); } }
class D { m(cb: (s: string) => string): string { return cb("d"); } }
function g(): any { return new D(); }
function h(): C { return g(); }
const c = h();
console.log(c.m((x) => String(typeof x)));

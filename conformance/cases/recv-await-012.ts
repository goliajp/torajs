// A function declared to return `C` whose body returns a value of any
// kind: an arrow handed to the method of what it returns reads the
// method of the value that is there.

class C { m(cb: (n: number) => string): string { return cb(1); } }
class D { m(cb: (s: string) => string): string { return cb("d"); } }
function g(): any { return new D(); }
function h(): C { return g(); }
const c = h();
console.log(c.m((x) => typeof x + ":" + x));

// Two sibling classes under one root declare `destroy` with different
// parameter lists, one of them a function-typed optional parameter,
// and a subclass overrides the longer one. The slot widens to the
// longest list; an omitted argument binds undefined (§10.2.11) in
// every row, the function-typed one included.

class Root {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
}
class A extends Root {
  destroy(err?: Error, cb?: (e: Error | null) => void): string {
    if (cb !== undefined) cb(err === undefined ? null : err);
    return "A " + this.name + " " + (err === undefined ? "none" : err.message) + " " + (cb === undefined);
  }
}
class B extends Root {
  destroy(err?: Error): string {
    return "B " + this.name + " " + (err === undefined ? "none" : err.message);
  }
}
class C extends A {
  destroy(err?: Error, cb?: (e: Error | null) => void): string {
    return "C<" + super.destroy(err, cb) + ">";
  }
}
const a: A = new A("a");
const c: A = new C("c");
const b = new B("b");
console.log(a.destroy());
console.log(a.destroy(new Error("x")));
console.log(c.destroy(new Error("y"), (e) => console.log("cb", e === null ? "null" : e.message)));
console.log(c.destroy());
console.log(b.destroy(new Error("z")));
console.log(b.destroy());

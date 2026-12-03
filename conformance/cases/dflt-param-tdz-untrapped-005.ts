// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: a class constructor.
//
// exit-code: 1
class C {
  v: any;
  constructor(a = b, b = 1) {
    this.v = a;
  }
}
console.log(new C(3).v);
console.log(new C().v);

// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: a method of a class declared in a function.
//
// exit-code: 1
function o() {
  class C {
    m(a = b, b = 1) {
      return a;
    }
  }
  console.log(new C().m(1));
  return new C().m();
}
console.log(o());

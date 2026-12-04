// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: `new` of the later parameter.
//
// exit-code: 1
function f(a = new b(), b = Object) {
  return typeof a;
}
console.log(f(11));
console.log(f());

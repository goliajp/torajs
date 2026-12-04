// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: a closure in a function declared in a function.
//
// exit-code: 1
function outer() {
  function g(f = () => b, b = f()) {
    return b;
  }
  return g();
}
console.log("start");
console.log(outer());

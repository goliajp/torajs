// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: a generator declared in a function.
//
// exit-code: 1
function outer() {
  function* g(a = b, b = 1) {
    yield a;
  }
  console.log(g(8).next().value);
  return g().next().value;
}
console.log(outer());

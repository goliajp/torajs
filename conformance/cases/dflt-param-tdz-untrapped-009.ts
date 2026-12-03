// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: an async function, whose returned promise rejects (§15.8.4 step 3).
//
// exit-code: 1
async function f(a = b, b = 1) {
  return a;
}
console.log("start");
f(8).then((v) => console.log(v));
f();

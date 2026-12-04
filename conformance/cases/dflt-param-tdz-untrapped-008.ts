// A parameter default that reads its own parameter or a later one
// throws a ReferenceError when the default is evaluated (§10.2.11,
// §9.1.1.1.6), in a program with no try, no throw and no mention of
// the error class: nothing catches it, so the host reports it and the
// process ends.
//
// Here: an object literal method.
//
// exit-code: 1
const o = {
  m(a = b, b = 1) {
    return a;
  },
};
console.log(o.m(7));
console.log(o.m());

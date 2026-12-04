// A function declared inside another function, a block, an arrow or a
// method has its own parameter environment (§10.2.11): a default that
// reads its own parameter or a later one throws a ReferenceError when
// it is evaluated, whatever an outer scope binds under that name.
//
// Here: a function declared in an arrow body.
//
// exit-code: 1
const o = () => {
  function g(a = b, b = 1) {
    return a;
  }
  console.log(g(4));
  return g();
};
console.log(o());

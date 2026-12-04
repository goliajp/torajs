// A function declared inside another function, a block, an arrow or a
// method has its own parameter environment (§10.2.11): a default that
// reads its own parameter or a later one throws a ReferenceError when
// it is evaluated, whatever an outer scope binds under that name.
//
// Here: a function declared in a function.
//
// exit-code: 1
function outer() {
  function inner(a = b, b = 1) {
    return a;
  }
  console.log(inner(5));
  return inner();
}
console.log(outer());

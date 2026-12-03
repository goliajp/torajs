// A function declared inside another function, a block, an arrow or a
// method has its own parameter environment (§10.2.11): a default that
// reads its own parameter or a later one throws a ReferenceError when
// it is evaluated, whatever an outer scope binds under that name.
//
// Here: its own parameter, with an outer binding of the same name.
//
// exit-code: 1
const x = 5;
function outer() {
  function inner(x = x) {
    return x;
  }
  console.log(inner(1));
  return inner();
}
console.log(outer());

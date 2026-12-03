// A function declared inside another function, a block, an arrow or a
// method has its own parameter environment (§10.2.11): a default that
// reads its own parameter or a later one throws a ReferenceError when
// it is evaluated, whatever an outer scope binds under that name.
//
// Here: the throw caught by the enclosing function.
function outer() {
  function inner(a = b, b = 1) {
    return a;
  }
  try {
    return inner();
  } catch (e: any) {
    return e.name;
  }
}
console.log(outer());

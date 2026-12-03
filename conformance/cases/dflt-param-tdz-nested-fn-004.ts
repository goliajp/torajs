// A function declared inside another function, a block, an arrow or a
// method has its own parameter environment (§10.2.11): a default that
// reads its own parameter or a later one throws a ReferenceError when
// it is evaluated, whatever an outer scope binds under that name.
//
// Here: a function declared in a method.
//
// exit-code: 1
class K {
  run() {
    function g(a = b, b = 1) {
      return a;
    }
    console.log(g(5));
    return g();
  }
}
console.log(new K().run());

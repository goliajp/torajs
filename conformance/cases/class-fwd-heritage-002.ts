// A class whose parent is declared after it, used as a type and
// constructed inside functions: the program compiles, and running it
// throws a ReferenceError where the class is written (§15.7.14,
// §9.1.1.1.6). bun treats the top-level class as hoisted and prints 3,
// so this case declares its output.
// exit-code: 1
function use(b: B) {
  return b.x + b.y;
}
function run() {
  return use(new B());
}
console.log("pre");
class B extends A {
  y = 2;
}
class A {
  x = 1;
}
console.log(run());

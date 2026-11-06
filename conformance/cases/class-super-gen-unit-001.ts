// a class written in a function is a new class per evaluation; its
// generator methods read super off that evaluation's home
function plain() {
  class U1 { *g() { yield 1; } }
  return new U1();
}
function withSuper() {
  class U2 { *g() { yield super.toString === Object.prototype.toString; } }
  return new U2();
}
function staticSuper() {
  class U3 { static *g() { yield super.call === Function.prototype.call; } }
  return U3;
}
function noGen() {
  class U4 { m() { return 1; } }
  return new U4();
}
console.log(Object.getPrototypeOf(plain()) === Object.getPrototypeOf(plain()));
console.log(Object.getPrototypeOf(withSuper()) === Object.getPrototypeOf(withSuper()), withSuper().g().next().value);
console.log(staticSuper() === staticSuper(), staticSuper().g().next().value);
console.log(Object.getPrototypeOf(noGen()) === Object.getPrototypeOf(noGen()));

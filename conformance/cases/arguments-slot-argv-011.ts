// Unrelated classes with one method name and a defaulted parameter:
// `arguments` counts what the call wrote, not the defaults it filled.
class C {
  s(a: number, b = 3) {
    return arguments.length + " " + b;
  }
}
class D {
  s(a: number, b = 4) {
    return arguments.length + " " + b + " " + arguments[2];
  }
}
const c = new C();
const d = new D();
console.log(c.s(1));
console.log(c.s(1, 5));
console.log(d.s(1, 2, 9));
console.log(d.s(1));
console.log(d.s(1, 2));

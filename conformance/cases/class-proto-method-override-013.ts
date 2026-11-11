// The only write of the program reaches a class prototype through
// Reflect.set (§28.1.13): the call finds it.
class C {
  m() {
    return 1;
  }
}
const c = new C();
Reflect.set(C.prototype, "m", () => 3);
console.log(c.m(), (c as any).m());

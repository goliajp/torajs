// The only write of the program reaches a class prototype through
// Object.assign ([[Set]] per own key, §20.1.2.1): the call finds it.
class C {
  m() {
    return 1;
  }
}
const c = new C();
Object.assign(C.prototype, { m: () => 2 });
console.log(c.m(), (c as any).m());

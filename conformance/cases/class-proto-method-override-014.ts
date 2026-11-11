// The only write of the program is a typed assignment to the method
// through a binding typed as the class: the call finds it.
class C {
  m() {
    return 1;
  }
}
const c = new C();
const p: C = C.prototype;
p.m = () => 4;
console.log(c.m(), (c as any).m());

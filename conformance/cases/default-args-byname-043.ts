// defaults the callee cannot take into its body today (a body with a
// direct eval, a nullable parameter whose body reads argument values)
// still run on the prototype and through any
const tag = "t";
const base = 7;
class C {
  e(f = () => tag) {
    eval("1");
    return f();
  }
  n(v: number | undefined = base) {
    return String(arguments[0]) + ":" + v;
  }
}
console.log(C.prototype.e(), (new C() as any).e(), new C().e());
console.log(C.prototype.n(), (new C() as any).n(), new C().n(2));

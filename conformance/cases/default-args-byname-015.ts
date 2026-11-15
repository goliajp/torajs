// a method reached through an any receiver evaluates its own default
// that closes over an outer name, for a missing argument and for a
// written undefined
class C {
  m(f = () => tag) {
    return f();
  }
}
const tag = "t";
console.log((new C() as any).m());
const a: any = new C();
console.log(a.m(), a.m(undefined), a.m(() => "given"));

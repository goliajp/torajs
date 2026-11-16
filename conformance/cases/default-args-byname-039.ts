// spread calls with an empty array or a written undefined take each
// default, literal, closing over an outer name, or typed
const tag = "t";
class C {
  l(v = 5) {
    return v;
  }
  o(f = () => tag) {
    return f();
  }
  t(v: number[] = []) {
    return v.length;
  }
}
const c = new C();
const none: any[] = [];
const und: any[] = [undefined];
console.log(c.l(...none), c.l(...und), c.o(...none), c.o(...und), c.t(...none), c.t(...und));
function f(v = 5, g = () => tag) {
  return v + g();
}
console.log(f(...none), f(...und));

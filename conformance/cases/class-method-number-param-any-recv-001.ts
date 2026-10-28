// an instance method's number parameter reached through an any
// receiver binds the argument as it is (§10.2.1.3): null stays null, a
// string stays a string; a number or a missing argument still runs the
// typed body. `add` reads `this` and had a twin before; `t` / `ty` /
// `isNull` are this-free and take one for the number slot alone
class K {
  base = 10;
  t(x: number) { return x; }
  ty(x: number) { return typeof x; }
  isNull(x: number) { return x === null; }
  add(x: number) { return this.base + x; }
}
const k: any = new K();
console.log(k.t(null), k.ty(null), k.isNull(null), k.add(null));
console.log(k.t("8"), k.ty("8"), k.add("8"));
console.log(k.t(true), k.t(), k.ty(undefined), k.add(1.5), k.t(42));
const u = new K();
console.log(u.t(3), u.add(4));

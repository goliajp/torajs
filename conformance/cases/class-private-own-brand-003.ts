// reading (not calling) a private method or accessor: §7.3.31
// PrivateGet finds a method / accessor through the object's brand
// (§7.3.32 PrivateElementFind on the [[PrivateElements]] §7.3.33
// PrivateMethodOrAccessorAdd filled), not through an own data entry,
// so an instance answers the function or runs the getter, and an
// object without the brand throws TypeError
const t = (f: () => any) => {
  try {
    console.log(f());
  } catch (e) {
    console.log("T", e instanceof TypeError);
  }
};
class A {
  #v = 3;
  #m() {
    return this.#v * 2;
  }
  get #g() {
    return this.#v + 1;
  }
  static #sm() {
    return 7;
  }
  static get #sg() {
    return 8;
  }
  static readM(o: any) {
    return typeof o.#m;
  }
  static callM(o: any) {
    const f = o.#m;
    return f.call(o);
  }
  static readG(o: any) {
    return o.#g;
  }
  static readSm(o: any) {
    return typeof o.#sm;
  }
  static readSg(o: any) {
    return o.#sg;
  }
}
const a = new A();
t(() => A.readM(a));
t(() => A.callM(a));
t(() => A.readG(a));
t(() => A.readSm(A));
t(() => A.readSg(A));
t(() => A.readM(Object.create(a)));
t(() => A.readG(Object.create(a)));
t(() => A.readSm(Object.create(A)));
t(() => A.readSg(Object.create(A)));
t(() => A.readM({}));
// a class evaluated once per call of its enclosing function
function unit(): any {
  class U {
    #m() {
      return "u";
    }
    get #g() {
      return "ug";
    }
    read(o: any) {
      const f = o.#m;
      return f.call(o) + o.#g;
    }
  }
  return U;
}
const U1 = unit();
const u: any = new U1();
t(() => u.read(u));
t(() => u.read(Object.create(u)));
t(() => u.read(new (unit())()));

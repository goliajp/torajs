// §7.3.31 PrivateGet against an object inheriting from an instance or a
// class object, beside objects a base constructor's return override
// stamped with the brand
class A {
  #x = 1;
  #m() {
    return 10;
  }
  get #acc() {
    return 20;
  }
  static #s = 5;
  static readS(o: any) {
    return o.#s;
  }
  readX(o: any) {
    return o.#x;
  }
  callM(o: any) {
    return o.#m();
  }
  readAcc(o: any) {
    return o.#acc;
  }
}
class Base {
  constructor(o: object) {
    return o;
  }
}
class Stamp extends Base {
  #y = 7;
  static readY(o: any) {
    return o.#y;
  }
}
const a = new A();
const o = Object.create(a);
const t = (f: () => unknown) => {
  try {
    console.log(f());
  } catch (e) {
    console.log((e as Error).constructor.name);
  }
};
t(() => a.readX(a));
t(() => a.readX(o));
t(() => a.callM(a));
t(() => a.callM(o));
t(() => a.readAcc(a));
t(() => a.readAcc(o));
t(() => A.readS(A));
t(() => A.readS(Object.create(A)));
const plain = { q: 1 };
new Stamp(plain);
t(() => Stamp.readY(plain));
t(() => Stamp.readY(Object.create(plain)));
const d: any = Object.create(null);
new Stamp(d);
t(() => Stamp.readY(d));

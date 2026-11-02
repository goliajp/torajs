// §7.3.31 PrivateGet reads the object's OWN private elements: an object
// inheriting from an instance has none, and reading one throws TypeError
class A {
  #x = 1;
  get x() {
    return this.#x;
  }
  static has(o: any) {
    return #x in o;
  }
  read(o: A) {
    return o.#x;
  }
}
const a = new A();
const o = Object.create(a);
try {
  console.log(o.x);
} catch (e) {
  console.log((e as Error).constructor.name);
}
console.log(A.has(o), A.has(a));
try {
  console.log(a.read(o));
} catch (e) {
  console.log(e instanceof TypeError);
}
console.log(a.x);

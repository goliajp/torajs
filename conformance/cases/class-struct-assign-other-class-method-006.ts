// An instance of another class reaches a class type through a builtin
// collection's or Promise's parameter, an object literal's field, a
// destructuring default, an interface and a cast, and a generic class
// takes a generic twin whose method reads another field. Each call
// runs the body of the class the instance was made from.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
const arr: N[] = [];
arr.push(new P());
console.log("push", arr[0].sum());
const m = new Map<string, N>();
m.set("a", new P());
console.log("map", m.get("a")!.sum());
const s = new Set<N>();
s.add(new P());
for (const v of s) console.log("set", v.sum());
Promise.resolve<N>(new P()).then((v) => console.log("promise", v.sum()));
const box: { n: N } = { n: new P() };
console.log("literal", box.n.sum());
const [d = new P() as N] = [] as N[];
console.log("destructure default", d.sum());
const { e = new P() }: { e?: N } = {};
console.log("object default", e.sum());
interface I {
  x: number;
  sum(): number;
}
const i: I = new P();
const viaI: N = i as N;
console.log("interface", viaI.sum());
class A<T> {
  v: T;
  constructor(v: T) {
    this.v = v;
  }
  get(): T {
    return this.v;
  }
}
class C<T> {
  v: T;
  w: T;
  constructor(v: T, w: T) {
    this.v = v;
    this.w = w;
  }
  get(): T {
    return this.w;
  }
}
const twin: A<number> = new C<number>(7, 8);
console.log("generic", twin.get());

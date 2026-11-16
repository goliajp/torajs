// a constructor's default closing over an outer name runs for new, new
// through any, Reflect.construct and an implicit derived constructor
const tag = "t";
class C {
  v: string;
  constructor(f = () => tag) {
    this.v = f();
  }
}
class D extends C {}
const K: any = C;
console.log(new C().v, new K().v, Reflect.construct(C, []).v, new D().v);

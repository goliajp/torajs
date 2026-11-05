// An `any` value spread into a method's or a constructor's function
// parameter is bound as it is (§10.2.1.3): a callable Proxy is called
// through its own [[Call]], a class object raises the TypeError a call
// of it raises, and a plain closure keeps its behaviour.
type F = (x: number) => number;
class Box {
  run(cb: F, x: number): number {
    return cb(x);
  }
}
class Holder {
  cb: F;
  constructor(cb: F) {
    this.cb = cb;
  }
  call(x: number): number {
    return this.cb(x);
  }
}
const b = new Box();
const px = new Proxy((x: number) => x + 1, {});
console.log("method proxy", b.run(...([px, 4] as any[])));
console.log("method closure", b.run(...([(x: number) => x * 2, 4] as any[])));
try {
  b.run(...([class {}, 1] as any[]));
} catch (e) {
  console.log("method class threw", e instanceof TypeError);
}
const h = new Holder(...([new Proxy((x: number) => x * 10, {})] as any[]));
console.log("ctor proxy", h.call(3));
const h2 = new Holder(...([(x: number) => x - 1] as any[]));
console.log("ctor closure", h2.call(3));
const h3 = new Holder(...([class {}] as any[]));
try {
  h3.call(1);
} catch (e) {
  console.log("ctor class threw", e instanceof TypeError);
}

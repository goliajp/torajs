// A face asserted on a member read keeps the Reference (§13.2.10):
// over a typed receiver whose member has that very face the call is the
// plain method call, and over any other member it reads the property
// and calls it with the receiver as `this`.
type F = () => string;
class Base {
  tag = "base";
  m(): string {
    return "Base.m:" + this.tag;
  }
}
class K extends Base {
  #secret = "s";
  f: () => string = () => "field";
  static label = "K";
  constructor() {
    super();
    this.tag = "k";
  }
  static sm(): string {
    return "static:" + this.label;
  }
  #p(): string {
    return "priv:" + this.#secret;
  }
  get g(): F {
    return () => "got";
  }
  m(): string {
    return "K.m:" + this.tag;
  }
  viaSuper(): string {
    return (super.m as F)();
  }
  viaPrivate(): string {
    return (this.#p as F)();
  }
  viaThis(): string {
    return (this.m as F)();
  }
}
const k = new K();
console.log((k.m as F)());
console.log(k.viaSuper());
console.log(k.viaPrivate());
console.log(k.viaThis());
console.log((K.sm as F)());
console.log((k.f as F)());
console.log((k.g as F)());
console.log((k.m as F)?.());
console.log((k.m as () => unknown)());
console.log((Math.max as (a: number, b: number) => number)(1, 2));
const asBase = k as Base;
console.log((asBase.m as F)());

const lit = {
  n: 2,
  twice(): number {
    return this.n * 2;
  },
};
console.log((lit.twice as () => number)());
let hits = 0;
for (let i = 0; i < 1000; i++) if ((k.m as F)() === "K.m:k") hits++;
console.log(hits);

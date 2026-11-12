// An `any` argument into a `number` parameter of a method a subclass
// overrides binds the value as passed (§10.2.1.3): the body sees the
// string, null, undefined or boolean itself and throws on it, through
// the base receiver and the overriding one alike. The second half
// passes `any` into a `string` constructor parameter and a `number`
// method parameter of the same hierarchy.

class Base {
  max = 10;
  setMax(n: number): this {
    if (typeof n !== "number") throw new TypeError("not a number: " + typeof n);
    this.max = n;
    return this;
  }
}
class Sub extends Base {
  setMax(n: number): this {
    console.log("sub sees", typeof n, n);
    return super.setMax(n);
  }
}
const vals: any[] = [3, "3", null, undefined, true];
const objs: Base[] = [new Base(), new Sub()];
for (const b of objs) {
  for (const v of vals) {
    try {
      b.setMax(v);
      console.log("ok", b.max);
    } catch (x: any) {
      console.log(x.name, x.message);
    }
  }
}

class R {
  k: number;
  tag: string;
  constructor(k: number, tag: string) {
    this.k = k;
    this.tag = tag;
  }
  m(x: number): string {
    return "R " + this.k + " " + typeof x + " " + x;
  }
}
class S extends R {
  m(x: number): string {
    return "S " + super.m(x);
  }
}
const args: any[] = [2, "two"];
const rs: R[] = [new R(1, args[0]), new S(5, args[1])];
for (const r of rs) {
  for (const v of args) console.log(r.m(v), r.tag, typeof r.tag);
  console.log(r.m(3));
}

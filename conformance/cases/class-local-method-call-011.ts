// a method value called with a foreign object: a local first bound to a
// fresh instance, then reassigned from the parameter
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q {
  sum(a: P, n: number): number {
    let r = new P();
    const first = r.get();
    r = a;
    return first * 100 + r.get() + n;
  }
}
const s: any = new Q().sum;
console.log(s.call(null, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 1));

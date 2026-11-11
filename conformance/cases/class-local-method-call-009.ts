// a method value called with a foreign object: an `as` assertion to the
// parameter's class changes no value
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q {
  sum(a: P, n: number): number {
    return (a as P).get() + n;
  }
}
const s: any = new Q().sum;
console.log(s.call(null, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 1));

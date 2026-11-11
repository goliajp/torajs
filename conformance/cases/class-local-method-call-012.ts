// a method value called with a foreign object: an arrow captures the
// parameter and calls its method
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q {
  sum(a: P, n: number): number {
    const f = () => a.get();
    return f() + n;
  }
}
const s: any = new Q().sum;
console.log(s.call(null, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 1));

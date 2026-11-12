// a method value called with a foreign object: a local annotated with the
// parameter's class still reads the object it was given
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q {
  sum(a: P, n: number): number {
    const c: P = a;
    return c.get() + n;
  }
}
const s: any = new Q().sum;
console.log(s.call(null, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 1));

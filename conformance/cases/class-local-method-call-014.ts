// a method value called with a foreign object: an arrow with a
// class-typed parameter, in an instance and in a static method, and a
// nested function handed both a foreign object and an instance
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q {
  k = 1;
  sum(a: P, n: number): number {
    const f = (x: P) => x.get() + this.k;
    return f(a) + n;
  }
  static twice(a: P, n: number): number {
    const f = (x: P | undefined): number => (x ? x.get() : 0);
    return f(a) * 2 + n + (this === Q ? 0 : 100);
  }
  both(a: P): string {
    function h(x: P): number {
      return x.get();
    }
    return h(a) + "/" + h(new P());
  }
}
const s: any = new Q().sum;
console.log(s.call({ k: 5 }, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 1));
const t: any = Q.twice;
console.log(t.call({}, { get: () => 4 }, 1), Q.twice(new P(), 1));
const b: any = new Q().both;
console.log(b.call(null, { get: () => 8 }), new Q().both(new P()));

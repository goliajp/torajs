// a method value called on another receiver: the method calls on a
// local that flows from a parameter go by name, while a fresh instance
// and a module-level instance keep their class
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
const g = new P();
class Q {
  sum(a: P, n: number): number {
    const c = a;
    return c.get() + n;
  }
  t(n: number): number {
    const r = new P();
    return g.get() + r.get() + n + this.k();
  }
  k(): number {
    return 0;
  }
}
const sum: any = new Q().sum;
console.log(sum.call(null, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 2));
const t: any = new Q().t;
console.log(new Q().t(1), t.call(new Q(), 1));
console.log(t.call({ k: () => 10 }, 1));

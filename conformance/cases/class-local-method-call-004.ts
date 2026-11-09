// a class-typed parameter, and a local copied from it
class P {
  v: number;
  constructor(v: number) {
    this.v = v;
  }
  get(): number {
    return this.v;
  }
}
class Q {
  sum(a: P, b: P): number {
    const c = a;
    return a.get() + b.get() + c.get();
  }
  pick(flag: boolean, a: P): number {
    const local = new P(flag ? 10 : 20);
    return local.get() + a.get();
  }
}
const q = new Q();
console.log(q.sum(new P(1), new P(2)));
console.log(q.pick(true, new P(5)), q.pick(false, new P(5)));

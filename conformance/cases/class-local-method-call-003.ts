// a method news up a different class and calls its methods
class Counter {
  n = 0;
  inc(by: number): number {
    this.n += by;
    return this.n;
  }
}
class Runner {
  label = "run";
  go(times: number): string {
    const c = new Counter();
    for (let i = 0; i < times; i++) c.inc(2);
    return this.label + ":" + c.inc(0);
  }
  idle(x: number): number {
    const c = new Counter();
    return c.inc(x);
  }
}
console.log(new Runner().go(3));

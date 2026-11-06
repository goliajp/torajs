// A method of a Promise subclass, read off an any value and re-bound
// with call and apply. No instance of a plain class escapes.
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
  twice(): number {
    return this.x * 2;
  }
}
class Q extends Promise<number> {
  label(): string {
    return "q:" + typeof this.then;
  }
}
console.log(new P(3).twice());
const q: any = new Q((r) => r(1));
const label = q.label;
console.log(label.call(Promise.resolve(2)));
console.log(label.apply(q, []));

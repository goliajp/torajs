// A method of a built-in's subclass, read off an any value and called
// on a different receiver. No instance of a plain class escapes, so
// nothing but the subclass itself can keep its method row.
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
  twice(): number {
    return this.x * 2;
  }
}
class M extends Map<string, number> {
  tag(): number {
    return this.size;
  }
}
const p = new P(5);
console.log(p.twice());
const a: any = new M();
const f = a.tag;
console.log(f.call(new Map([["x", 1]])));
console.log(f.call(a));

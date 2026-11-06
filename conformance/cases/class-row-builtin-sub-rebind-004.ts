// A method of an Error subclass, read off an any value and re-bound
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
class E extends Error {
  shout(suffix: string): string {
    return this.message.toUpperCase() + suffix;
  }
}
console.log(new P(3).twice());
const err: any = new E("boom");
const shout = err.shout;
console.log(shout.call(new Error("other"), "!"));
console.log(shout.apply(new TypeError("t"), ["."]));
console.log(err.shout("?"));

// Methods of subclasses of Array, Error and Promise, read off any
// values and re-bound with call, apply and Reflect.apply.
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
  twice(): number {
    return this.x * 2;
  }
}
class A extends Array<number> {
  total(): number {
    let s = 0;
    for (let i = 0; i < this.length; i++) s += this[i];
    return s;
  }
}
class E extends Error {
  shout(suffix: string): string {
    return this.message.toUpperCase() + suffix;
  }
}
class Q extends Promise<number> {
  label(): string {
    return "q:" + typeof this.then;
  }
}
console.log(new P(3).twice());
const arr: any = A.from([1, 2, 3]);
const total = arr.total;
console.log(total.call([10, 20]));
console.log(total.apply([4, 5, 6], []));
console.log(Reflect.apply(total, [7], []));
console.log(arr.total());
const err: any = new E("boom");
const shout = err.shout;
console.log(shout.call(new Error("other"), "!"));
console.log(shout.apply(err, ["?"]));
console.log(Reflect.apply(shout, new TypeError("t"), ["."]));
const q: any = new Q((r) => r(1));
const label = q.label;
console.log(label.call(Promise.resolve(2)));
console.log(Reflect.apply(label, q, []));

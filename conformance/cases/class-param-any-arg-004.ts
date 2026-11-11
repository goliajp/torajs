// An `any` argument into a class-typed parameter of a plain function,
// in a program that re-parents an instance and writes a prototype: an
// instance of a class of the same layout and no relation answers its
// own method, a nullish value throws a TypeError, every widened
// argument decides the call, a throw out of the class's method reaches
// the caller's `catch`, a body that keeps the parameter keeps the
// object it was handed, and an instance given another prototype by
// `Object.setPrototypeOf` answers that prototype's method.
class P {
  v = 3;
  get(): number {
    if (this.v < 0) {
      throw new RangeError("negative " + this.v);
    }
    return this.v;
  }
}
class Q extends P {
  get(): number {
    return this.v + 40;
  }
}
class Twin {
  v = 3;
  get(): number {
    return this.v + 500;
  }
}

function call(x: P): number {
  return x.get();
}
function pair(x: P, y: P): number {
  return x.get() * 100 + y.get();
}
function scaled(n: number, x: P): number {
  return n * x.get();
}
let kept: P | null = null;
function keep(x: P): P {
  kept = x;
  return x;
}

const p: any = new P();
const q: any = new Q();
const twin: any = new Twin();
const own: any = { get: () => 9 };
console.log(call(p), call(q), call(twin), call(own));

for (const v of [null, undefined] as any[]) {
  try {
    console.log(call(v));
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}

console.log(pair(p, q), pair(p, own), pair(own, p), pair(twin, q));
const two: any = 2;
const twoStr: any = "2";
console.log(scaled(two, p), scaled(two, own), scaled(twoStr, p), scaled(two, twin));

const neg: any = new P();
neg.v = -1;
try {
  console.log(call(neg));
} catch (e) {
  console.log(e instanceof RangeError, (e as Error).message);
}
try {
  console.log(pair(p, neg));
} catch (e) {
  console.log(e instanceof RangeError, (e as Error).message);
}

let sum = 0;
for (let i = 0; i < 1000; i++) {
  const fresh: any = new P();
  fresh.v = i;
  const back = keep(fresh);
  sum += back.v + kept!.v;
}
console.log(sum, kept!.v, kept === keep(kept as any));

const moved: any = new P();
Object.setPrototypeOf(moved, Twin.prototype);
console.log(call(moved), call(p), moved instanceof P, moved instanceof Twin);
const back: any = new Q();
Object.setPrototypeOf(back, P.prototype);
console.log(call(back), pair(back, q));

P.prototype.get = function (this: P) {
  return this.v * 1000;
};
console.log(call(p), call(q), call(twin), pair(p, q), scaled(two, p));
console.log(keep(p).get(), kept === p);

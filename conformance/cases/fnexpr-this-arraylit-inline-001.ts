// Function expressions written straight into array literals read the
// receiver each call site hands them, however the element is read back.
class E {
  n = 1;
}
const e = new E();

const fs = [
  function (this: E, x: number) {
    return this.n + x;
  },
  function (this: E, x: number) {
    return this.n * x;
  },
];
for (const f of fs) console.log(f.call(e, 5));
console.log(fs[0].call(e, 2), fs[1].apply(e, [3]));
const first = fs[0];
console.log(first.call(e, 8));

// typed element slot, rest-tail element slot
const typed: Array<(this: E, x: number) => number> = [
  function (this: E, x: number) {
    return this.n + x;
  },
];
console.log(typed[0].call(e, 10));
type L = (this: E, ...args: any[]) => void;
const ls: L[] = [
  function (this: E, x: number) {
    console.log("a", this.n, x);
  },
  function (this: E, a: number, b: number) {
    console.log("b", this.n + a + b);
  },
];
for (const l of ls) l.call(e, 7, 8);
for (const l of ls) l.apply(e, [9, 10]);
ls[1].call(e, 2, 3);

// handed to an array method without a thisArg: `this` is undefined
const cbs = [
  function (this: E, x: number) {
    return typeof this + x;
  },
];
console.log([1, 2].map(cbs[0]).join(","));
const pick = [
  function (this: E, x: number) {
    return this === undefined && x > 1;
  },
];
console.log([1, 2, 3].filter(pick[0]).join(","));

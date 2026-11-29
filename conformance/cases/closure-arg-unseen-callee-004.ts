// A builtin's method takes a callback of another face through its own
// entry: arrays, a subclass of Array, maps, sets and promises.
const xs = [1, 2, 3];
console.log(xs.filter((x: any) => x > 1).join(","));
console.log(xs.some((x: any) => x > 2), xs.every((x: any) => x > 0));
console.log(xs.findLast((x: any) => x < 3), xs.findIndex((x: any) => x === 2));
console.log(xs.toSorted((a: any, b: any) => b - a).join(","));

class A extends Array<number> {}
const a = new A();
a.push(1, 2);
console.log(a.map((x: any) => x + 1).join(","));

const m = new Map<string, number>([["k", 2]]);
m.forEach((v: any, key: any) => console.log(key, v));
new Set<number>([5]).forEach((v: any) => console.log("set", v));

Promise.resolve(1)
  .then((x: any) => x + 1)
  .then((x: any) => console.log(x, typeof x));

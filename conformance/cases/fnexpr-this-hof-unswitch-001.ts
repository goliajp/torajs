// A callback the array methods cannot resolve statically, read anew on
// every pass of an outer loop: one pass hands a plain arrow, the next a
// function expression that reads `this`. Each call decides the receiver
// from the callback it got, with and without a thisArg.
class E {
  k = 10;
}
const e = new E();
const fs = [
  (x: number): number => x * 2,
  function (this: E | undefined, x: number): number {
    return this === undefined ? -x : this.k + x;
  },
];
const xs = [1, 2, 3];
for (let p = 0; p < 4; p++) {
  const f = fs[p % 2];
  console.log(p, xs.map(f).join(","), xs.map(f, e).join(","));
  console.log(p, xs.filter(f, e).length, xs.find(f, e), xs.findIndex(f), xs.some(f, e));
  console.log(p, xs.reduce((a: number, x: number) => a + f(x), 0));
  let s = 0;
  xs.forEach((x: number) => {
    s += x;
  });
  xs.forEach(f, e);
  console.log(p, s, Array.from(xs, f, e).join(","));
}

function run(g: (x: number) => number, t: E | undefined): string {
  const out: number[] = [];
  for (let i = 0; i < 2; i++) {
    out.push(...[4, 5].map(g, t));
  }
  return out.join(",");
}
console.log(run(fs[0], e), run(fs[1], e), run(fs[1], undefined));

const red = [
  (a: number, x: number): number => a + x,
  function (this: E | undefined, a: number, x: number): number {
    return a + x + (this === undefined ? 100 : 0);
  },
];
for (const r of red) {
  console.log([1, 2].reduce(r, 0), [1, 2].reduceRight(r, 0));
}

const vs = [
  (v: number): void => {
    console.log("plain", v);
  },
  function (this: E, v: number): void {
    console.log("recv", this.k + v);
  },
];
for (const v of vs) {
  new Map<string, number>([["a", 1]]).forEach(v, e);
  new Set([5]).forEach(v, e);
}

// An object-element array takes the insertion sort; the comparator is
// called with an undefined receiver (§23.1.3.30.2 SortCompare).
interface P {
  n: number;
}
const cmps = [
  (a: P, b: P): number => a.n - b.n,
  function (this: E | undefined, a: P, b: P): number {
    return this === undefined ? b.n - a.n : 0;
  },
];
for (let p = 0; p < 4; p++) {
  const objs: P[] = [{ n: 3 }, { n: 1 }, { n: 2 }];
  objs.sort(cmps[p % 2]);
  console.log(p, objs.map((o: P) => o.n).join(","));
}

// reduce / reduceRight without an initial value start from the first
// (last) element and call the reducer with an undefined receiver.
for (let i = 0; i < red.length; i++) {
  console.log(i, [1, 2].reduce(red[i]), [1, 2, 3].reduceRight(red[i]));
}

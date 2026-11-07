// A callback the array methods cannot resolve statically, in a program
// holding a function expression that reads `this`: an explicit thisArg
// reaches a cell that takes a receiver, a plain arrow keeps its own
// call, and the arguments evaluate in order.
class E {
  name = "E";
  k = 10;
}
const e = new E();
const fs = [
  function (this: E, x: number): number {
    return this.k + x;
  },
];
console.log([1, 2].map(fs[0], e).join(","));
console.log([1, 2].filter(fs[0], { k: -1 }).join(","));
console.log([1, 2].find(fs[0], e));
console.log([1, 2].some(fs[0], { k: -1 }));
const sq = (x: number) => x * x;
const getSq = () => sq;
console.log([1, 2, 3].map(sq).join(","), [1, 2, 3].map(getSq()).join(","));
console.log([1, 2, 3].map(sq, e).join(","));
const vs = [
  function (this: E, v: number): void {
    console.log(this.k + v);
  },
];
new Map<string, number>([["a", 1]]).forEach(vs[0], e);
new Set([5]).forEach(vs[0], e);
console.log(Array.from([1, 2], fs[0], e).join(","));
const gs = [
  function (this: E, x: number): number[] {
    return [this.k, x];
  },
];
console.log([1, 2].flatMap(gs[0], e).join(","));

// §23.1.3.24: the initial value evaluates before any argument after it
const log: string[] = [];
const r = [1, 2].reduce(
  (a: number, b: number) => a + b,
  (log.push("init"), 0),
  log.push("extra"),
);
console.log(r, log.join(","));

// a trailing argument that throws after an object-literal thisArg
function thrower(): number {
  throw new Error("t");
}
let caught = 0;
for (let i = 0; i < 3; i++) {
  try {
    [1].map(fs[0], { k: i }, thrower());
  } catch {
    caught++;
  }
}
console.log(caught);

// a hole the find family visits reaches an `arguments` reader as undefined
const xs: number[] = [1, 2];
xs.length = 4;
console.log(
  xs.findIndex(function (x: number): boolean {
    return arguments[0] === undefined;
  }),
);

// `g?.call(t)` on a function type that admits undefined keeps the thisArg
type G = (this: E, x: number) => string;
function h(this: E, x: number): string {
  return this.name + ":" + x;
}
function run(g: G | undefined): string | undefined {
  return g?.call(e, 6);
}
console.log(run(h), run(undefined));

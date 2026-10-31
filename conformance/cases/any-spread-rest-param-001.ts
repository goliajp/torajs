// An `any` value spread into a typed rest parameter. §13.3.8.1 walks
// the value's iterator and §10.2.11 binds the rest parameter to a
// fresh array of what it yielded, as yielded: a string element stays
// a string under a `number[]` annotation.
function r(...xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  console.log(xs.length, s);
  return s;
}
const a: any = [1, 2];
r(...a);
r(1, ...a);
r(...a, 3);
r(1, 2, 3);

function q(h: string, ...xs: number[]) {
  console.log(h, xs.length, xs[0]);
}
q("h", ...a);

// iterables that are not arrays
const st: any = new Set([4, 5, 6]);
r(...st);
function* gen(): any {
  yield 7;
  yield 8;
}
const it: any = gen();
r(...it);
const str: any = "ab";
function strs(...ss: string[]) {
  return ss.join("-");
}
console.log(strs(...str));

// nothing to spread
const e: any = [];
r(...e);
r(0, ...e);

// an element of another kind binds as it is
const mixed: any = ["a", 1];
console.log(r(...mixed));
const sv: any = ["p", 2, null];
console.log(strs(...sv));

// object elements
interface P {
  x: number;
}
function px(...ps: P[]) {
  let s = 0;
  for (const p of ps) s += p.x;
  console.log(ps.length, s);
}
const objs: any = [{ x: 1 }, { x: 5 }];
px(...objs);
px({ x: 9 });

// the rest array is fresh, and a recursive spread of it stays typed
function mut(...xs: number[]) {
  xs.push(9);
  return xs.length;
}
const src: any = [1];
console.log(mut(...src), src.length);
function rec(...xs: number[]): number {
  return xs.length === 0 ? 0 : xs[0] + rec(...xs.slice(1));
}
const three: any = [1, 2, 3];
console.log(rec(...three));

// a value that is not iterable throws at the call
try {
  const n: any = 5;
  r(...n);
} catch (err) {
  console.log("caught", err instanceof TypeError);
}

// a class method and a nested declaration take the same call
class C {
  m(...xs: number[]) {
    console.log(xs.length, typeof xs[1]);
  }
}
new C().m(...mixed);
function outer() {
  function inner(...xs: number[]) {
    console.log(xs.length, typeof xs[1]);
  }
  inner(...mixed);
}
outer();

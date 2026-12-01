// An array handed through `any` to a function whose parameter is
// declared `number[]`: its elements are read as they were stored
// (§10.2.1.3 binds the argument as passed), so `xs[0] + 1` on a string
// element concatenates, whether the array was written as `any[]`, was
// written through an `any` alias before the call or during it, or the
// parameter takes its type from the function's declared type, and a
// rest parameter gets each argument as passed.
type OpA = (xs: number[]) => number;
const implA: OpA = (xs: number[]) => xs[0] + 1;
const v: any[] = ["a", 2];
console.log((implA as any)(v));
console.log((implA as any)([1, 2]));

const h: OpA = (xs) => xs[0] + 1;
const w: any[] = ["b"];
console.log((h as any)(w));

const before = (xs: number[]) => xs[0] + 1;
const a: number[] = [1];
const u: any = a;
u[0] = "s";
const fb: any = before;
console.log(fb(a));

const c: number[] = [1, 2];
const cu: any = c;
function poke() {
  cu[0] = "t";
}
const during = (xs: number[]) => {
  poke();
  return xs[0] + 1;
};
const fd: any = during;
console.log(fd(c));

const nested = (xs: number[][]) => xs[0][0] + 1;
const fn: any = nested;
console.log(fn([[1]]), fn([["n"]]));

// a rest whose array escapes to `any`
const restFn = (...xs: number[]) => {
  const u: any = xs;
  return xs[0] + 1;
};
const rf: any = restFn;
console.log(rf("r"), rf(2));

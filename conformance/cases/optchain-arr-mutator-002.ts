// An array that may be absent: `?.pop()` / `?.shift()` / `?.unshift(v)`
// answer undefined without touching anything when it is, mutate it
// when it is not, and leave the arguments unevaluated on the miss.
function popParam(a: number[] | undefined): number | undefined {
  return a?.pop();
}
console.log(popParam([1, 2, 3]), popParam(undefined));

function shiftNullable(a: string[] | null) {
  return a?.shift();
}
console.log(shiftNullable(["x", "y"]), shiftNullable(null));

function popInBody(xs: number[]) {
  xs?.pop();
  return xs.length;
}
console.log(popInBody([1, 2, 3]));

let local: number[] | undefined = undefined;
console.log(local?.pop());
local = [4, 5];
console.log(local?.pop(), local?.length);

class Holder {
  arr?: number[];
}
const h = new Holder();
console.log(h.arr?.pop());
h.arr = [4, 5];
console.log(h.arr?.pop(), h.arr?.shift(), h.arr.length);

let u: number[] | undefined = [1] as number[] | undefined;
console.log(u?.unshift(0), u?.join(","));
u = undefined;
console.log(u?.unshift(0));

let hits = 0;
function side() {
  hits++;
  return 1;
}
const missing: number[] | undefined = undefined as number[] | undefined;
console.log(missing?.unshift(side()), hits);

function results(xs: number[] | undefined) {
  const r = xs?.pop();
  console.log(xs?.pop() ?? -1, typeof xs?.shift(), r === undefined);
}
results(undefined);
results([1, 2, 3]);

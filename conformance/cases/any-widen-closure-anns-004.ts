// A return type written on a closure an any-widened body builds holds
// only while the body still returns that type once the widened
// parameter binds as passed: a closure handing back an element answers
// the element itself, while one whose body returns a number by its own
// operators keeps its number return.
function ident(xs: number[]) { return xs.map((x): number => x).join(); }
function viaFn(xs: number[]) { return xs.map(function (x): number { return x; }).join(); }
function head(xs: number[]) { const g = (): number => xs[0]; return typeof g(); }
function product(xs: number[]) { return xs.map((x): number => x * 2).join(); }
function branch(xs: number[]) {
  return xs.map((x): string => (x === 1 ? "one" : x)).join("|");
}
function kinds(xs: number[]) { return xs.map((x): number => x).map((v) => typeof v).join(); }
function sum(xs: number[]) { return xs.reduce((s, x): number => s + x, 0); }
const mixed: any = ["a", 1, null];
const nums: any = [4, 5];
const typed: number[] = [4, 5];
console.log(ident(mixed), ident(nums), ident(typed));
console.log(viaFn(mixed), viaFn(nums), viaFn(typed));
console.log(head(mixed), head(nums), head(typed));
console.log(product(mixed), product(nums), product(typed));
console.log(branch(mixed), branch(nums), branch(typed));
console.log(kinds(mixed), kinds(nums), kinds(typed));
console.log(sum(mixed), sum(nums), sum(typed));

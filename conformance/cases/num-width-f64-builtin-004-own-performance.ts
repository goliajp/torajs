// A program's own `performance` is an ordinary object: its integer `now()`
// stays an integer in every slot it reaches.
const performance = {
  now(): number {
    return 3;
  },
};
let last = -1;
function write(): void {
  last = performance.now();
}
write();
console.log("module let", last);
function plusOne(n: number): number {
  return n + 1;
}
console.log("number param", plusOne(performance.now()));
function read(): number {
  return performance.now();
}
console.log("function return", read());
const o = { t: 0 };
o.t = performance.now();
console.log("object field", o.t);
const xs: number[] = [];
xs.push(performance.now());
console.log("push", xs[0], Number.isInteger(xs[0]));

// `concat`, `with` and `Array.of` given an element of a string array that
// arrived through `any`: each product holds the number, and dropping the
// products at function exit, used or not, must not read it as a string
const q: any = [1, 2];
let m: string[] = [];
m = q as string[];
function f(x: string[]): string {
  const r = ["a"].concat(x[0]);
  const w = ["a"].with(0, x[0]);
  const o = Array.of(x[0]);
  return typeof r[1] + " " + typeof w[0] + " " + typeof o[0];
}
function g(x: string[]): void {
  const w = ["a"].with(0, x[0]);
}
function h(x: string[]): string {
  const w = ["a"].with(0, x[0]);
  return typeof w[0];
}
console.log(f(m));
g(m);
console.log(h(m));
console.log("done");

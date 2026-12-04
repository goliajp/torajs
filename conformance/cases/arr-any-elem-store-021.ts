// a value `with` stores into a string array keeps its kind when it came
// from an array that arrived through `any`: the product holds the number,
// and dropping the product at scope exit must not read it as a string
const q: any = [1, 2];
let m: string[] = [];
m = q as string[];
function f(x: string[]): void {
  const w = ["a", "b"].with(0, x[0]);
  console.log(typeof w[0], typeof w[1], w.length);
}
function g(x: string[]): string {
  const w = ["a", "b"].with(1, x[1]);
  return "" + w.length + typeof w[1];
}
f(m);
console.log(g(m));
console.log("done");

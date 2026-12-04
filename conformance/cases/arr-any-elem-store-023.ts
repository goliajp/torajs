// `with` and `toSpliced` on a number array store a string that came from
// an array that arrived through `any` as it is
const q: any = ["s", 2];
let m: number[] = [];
m = q as number[];
function f(x: number[]): void {
  const w = [1, 2].with(0, x[0]);
  const v = [1, 2].toSpliced(0, 1, x[0]);
  console.log(typeof w[0], w[0], typeof v[0], v[0], w.length + v.length);
}
f(m);
console.log("done");

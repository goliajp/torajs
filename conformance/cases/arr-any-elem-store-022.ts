// an item `toSpliced` inserts into a string array keeps its kind when it
// came from an array that arrived through `any`
const q: any = [1, 2];
let m: string[] = [];
m = q as string[];
function f(x: string[]): void {
  const w = ["a", "b"].toSpliced(1, 0, x[0]);
  console.log(typeof w[0], typeof w[1], typeof w[2], w.length);
  const v = ["a", "b"].toSpliced(0, 1, x[1], x[0]);
  console.log(typeof v[0], typeof v[1], typeof v[2], v.length);
}
f(m);
console.log("done");

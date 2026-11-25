// Array.from whose mapping function grows the source and later shortens it
const arr: string[] = [];
for (let i = 0; i < 3; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function step(v: string, i: number): string {
  if (i === 1) { arr.push("a"); arr.push("b"); }
  if (i === 3) { arr.length = 4; churn(); }
  return v + "|" + v.length;
}
const out = Array.from(arr, step);
console.log(out.join(","), arr.length);

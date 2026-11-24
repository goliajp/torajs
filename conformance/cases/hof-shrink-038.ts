// Array.from over a parameter that aliases an array the mapping function shortens by name
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function step(v: string): string { shrink(); seen += v + "|" + v.length + ","; return v; }
function run(xs: string[]): string[] { return Array.from(xs, step); }
const out = run(arr);
console.log(seen, arr.length, out.length);

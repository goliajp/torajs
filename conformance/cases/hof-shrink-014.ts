// forEach over a parameter that aliases an array the callback shortens by name
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function step(v: string): void { shrink(); seen += v + "|" + v.length + ","; }
function run(xs: string[]): void { xs.forEach(step); }
run(arr);
console.log(seen, arr.length);

// forEach over a parameter alias whose callback shortens the source, then reads its own element
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function step(v: string): void { if (v === "v1") shrink(); seen += v + "|" + v.length + ","; }
function run(xs: string[]): void { xs.forEach(step); }
run(arr);
console.log(seen, arr.length);

// some over a source with a hole whose predicate shortens it, then reads its own element
const arr: string[] = [];
for (let i = 0; i < 6; i++) { arr[i] = "v" + i; }
delete arr[4];
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function cut(xs: string[]): void { xs.length = 1; churn(); }
function step(v: string): boolean { if (v === "v1") cut(arr); seen += v + "|" + v.length + ","; return false; }
function run(xs: string[]): boolean { return xs.some(step); }
console.log(run(arr), seen, arr.length);

// find whose predicate cuts off the element it then reports as found; the result outlives the cut
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function step(v: string): boolean { if (v === "v2") { shrink(); return true; } return false; }
function run(xs: string[]): string | undefined { return xs.find(step); }
const r = run(arr);
churn();
console.log(r === undefined ? "u" : r + "|" + r.length, arr.length, junk.length);

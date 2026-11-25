// some whose predicate shortens the source through a parameter alias, then reads its own element
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function step(v: string): boolean { if (v === "v1") shrink(); seen += v + "|" + v.length + ","; return false; }
function run(xs: string[]): boolean { return xs.some(step); }
console.log(run(arr), seen, arr.length);

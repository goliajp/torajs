// find whose predicate shortens the source and then throws; the catch reads what the predicate saw
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function step(v: string): boolean {
  if (v === "v1") { shrink(); seen = v + "|" + v.length; throw new Error("stop at " + v); }
  return false;
}
function run(xs: string[]): string | undefined { return xs.find(step); }
try { run(arr); } catch (e) { churn(); console.log((e as Error).message, seen, arr.length); }

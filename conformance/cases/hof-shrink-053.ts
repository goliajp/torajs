// findLastIndex whose predicate overwrites the current slot, then reads its own element
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
const at = arr.findLastIndex((v, i) => {
  arr[i] = "n" + i + junk.length;
  churn();
  seen += v + "|" + v.length + ",";
  return v === "v0";
});
console.log(at, seen, arr[0]);

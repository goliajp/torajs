// Reflect.apply of pop on the array a forEach walks
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
arr.forEach((v) => { seen += v + "|" + v.length + ","; Reflect.apply(Array.prototype.pop, arr, []); Reflect.apply(Array.prototype.pop, arr, []); churn(); });
console.log(seen, arr.length);

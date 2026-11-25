// forEach through a callback binding reassigned to one that shortens the source
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
let cb = (v: string): void => { seen = seen + v + ","; };
cb = (v: string): void => { arr.length = 1; churn(); seen = seen + v + "|" + v.length + ","; };
function run(xs: string[]): void { xs.forEach(cb); }
run(arr);
console.log(seen, arr.length);

// forEach whose callback calls a closure that shortens the source
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
const cut = () => { arr.length = 1; churn(); };
arr.forEach((v) => { cut(); seen += v + "|" + v.length + ","; });
console.log(seen, arr.length);

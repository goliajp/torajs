// forEach whose callback writes the source length through a string key
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
arr.forEach((v) => { arr["length"] = 1; churn(); seen += v + "|" + v.length + ","; });
console.log(seen, arr.length);

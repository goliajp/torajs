// forEach whose callback overwrites the current slot, then reads its element parameter
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
arr.forEach((v, i) => { arr[i] = "n" + i + junk.length; churn(); seen += v + "|" + v.length + ","; });
console.log(seen, arr.length);

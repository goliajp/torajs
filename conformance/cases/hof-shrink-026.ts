// forEach whose callback shortens the source through an object field
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
const box = { items: arr };
arr.forEach((v) => { box.items.length = 1; churn(); seen += v + "|" + v.length + ","; });
console.log(seen, arr.length);

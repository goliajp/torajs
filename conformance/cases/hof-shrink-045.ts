// for-of whose body overwrites the current slot, then reads the loop variable
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
let k = 0;
for (const v of arr) { arr[k] = "n" + k + junk.length; k++; churn(); seen += v + "|" + v.length + ","; }
console.log(seen, arr.length);

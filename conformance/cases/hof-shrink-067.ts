// for-of over a parameter alias whose body shortens the source, then reads the loop variable
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
function shrink(): void { arr.length = 1; churn(); }
function run(xs: string[]): void { for (const v of xs) { shrink(); seen += v + "|" + v.length + ","; } }
run(arr);
console.log(seen, arr.length);

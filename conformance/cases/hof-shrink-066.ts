// for-of whose body shortens the source through a replaced push, then reads the loop variable
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk[junk.length] = "x" + i + junk.length; }
function cut(a: string[]): void { a.length = 1; churn(); }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
for (const v of arr) { arr.push("z"); seen += v + "|" + v.length + ","; }
console.log(seen, arr.length);

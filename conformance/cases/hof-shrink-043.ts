// map with an integer product whose callback shortens the source, then reads its element
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk[junk.length] = "x" + i + junk.length; }
function cut(a: string[]): void { a.length = 1; churn(); }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const lens = arr.map((s, i) => { if (i === 1) arr.push("z"); return s.length | 0; });
console.log(lens.length, arr.length, String(lens));

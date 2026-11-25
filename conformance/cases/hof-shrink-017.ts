// map with an integer product whose source a replaced push shortens: cut indices are holes
const arr: string[] = [];
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
const junk: string[] = [];
function churn(): void { for (let i = 0; i < 8; i++) junk[junk.length] = "x" + i + junk.length; }
function cut(a: string[]): void { a.length = 1; churn(); }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const lens = arr.map((s, i) => { const n = s.length | 0; if (i === 1) arr.push("z"); return n; });
console.log(lens.length, arr.length, String(lens), 2 in lens, 1 in lens);

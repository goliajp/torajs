// forEach whose callback shortens the source through a replaced push, then reads its own element
const junk: string[] = [];
function churn(): void { for (let i = 0; i < 8; i++) junk[junk.length] = "x" + i + junk.length; }
Array.prototype.push = function (this: string[]): number { this.length = 1; churn(); return 1; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
xs.forEach((v) => { if (v === "v1") xs.push("z"); seen = seen + v + "|" + v.length + ","; });
console.log(seen, xs.length);

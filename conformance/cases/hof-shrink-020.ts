// some and every whose predicates call a replaced pop that shortens the array through this
function cut(a: string[]): void { a.length = 1; }
Array.prototype.pop = function (this: string[]): string | undefined { cut(this); return undefined; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const s = xs.some((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.pop(); return false; });
console.log(seen, xs.length, s);
const ys: string[] = [];
for (let i = 0; i < 5; i++) { ys[i] = "w" + i; }
let seen2 = "";
const e = ys.every((v) => { seen2 = seen2 + v + "|" + v.length + ","; if (v === "w1") ys.pop(); return true; });
console.log(seen2, ys.length, e);

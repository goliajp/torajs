// map over string[] whose callback calls a replaced pop that shortens the array through this
function cut(a: string[]): void { a.length = 1; }
Array.prototype.pop = function (this: string[]): string | undefined { cut(this); return undefined; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const r = xs.map((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.pop(); return v + "m"; });
console.log(seen, xs.length, r.length, r[0], r[1]);

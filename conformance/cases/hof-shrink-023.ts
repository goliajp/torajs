// map where the pop replacement goes through an any-typed prototype
function cut(a: string[]): void { a.length = 1; }
(Array.prototype as any).pop = function (this: string[]): undefined { cut(this); return undefined; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const r = xs.map((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.pop(); return v + "m"; });
console.log(seen, xs.length, r.length, r[0], r[1]);

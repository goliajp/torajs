// map over number[] whose callback calls a replaced pop that shortens the array through this
function cut(a: number[]): void { a.length = 1; }
Array.prototype.pop = function (this: number[]): number | undefined { cut(this); return undefined; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const r = xs.map((v) => { seen = seen + v + ","; if (v === 2) xs.pop(); return v * 10; });
console.log(seen, xs.length, r.length, r[0], r[1]);

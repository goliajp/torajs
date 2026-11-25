// map over number[] where the replaced pop shortens this directly
Array.prototype.pop = function (this: number[]): number | undefined { this.length = 1; return undefined; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const r = xs.map((v) => { seen = seen + v + ","; if (v === 2) xs.pop(); return v * 10; });
console.log(seen, xs.length, r.length, r[0], r[1]);

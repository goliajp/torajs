// Array.from over number[] whose mapping function shortens the source through a replaced push
function cut(a: number[]): void { a.length = 1; }
Array.prototype.push = function (this: number[]): number { cut(this); return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const r: number[] = Array.from(xs, (v) => { seen = seen + v + ","; if (v === 2) xs.push(9); return v; });
console.log(seen, xs.length, r.length, r.join("+"));

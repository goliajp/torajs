// map over number[] whose callback shortens the array: cut indices are holes in the product
function cut(a: number[]): void { a.length = 1; }
Array.prototype.push = function (this: number[]): number { cut(this); return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const ys = xs.map((v) => { seen = seen + v + ","; if (v === 2) xs.push(9); return v * 10; });
console.log(seen, xs.length, ys.length, ys.join("+"));

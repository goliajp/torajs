// forEach over number[] whose callback calls a replaced push that shortens the array through this
function cut(a: number[]): void { a.length = 1; }
Array.prototype.push = function (this: number[]): number { cut(this); return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
xs.forEach((v) => { seen = seen + v + ","; if (v === 2) xs.push(9); });
console.log(seen, xs.length);

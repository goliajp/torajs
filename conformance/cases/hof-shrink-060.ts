// for-of over a number array whose body shortens it through a replaced push
function cut(a: number[]): void { a.length = 1; }
Array.prototype.push = function (this: number[]): number { cut(this); return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
for (const v of xs) { seen = seen + v + ","; if (v === 2) xs.push(9); }
console.log(seen, xs.length);

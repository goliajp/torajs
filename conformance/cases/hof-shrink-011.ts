// reduceRight over number[] whose reducer shortens the array through a replaced push
function cut(a: number[]): void { a.length = 1; }
Array.prototype.push = function (this: number[]): number { cut(this); return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const r = xs.reduceRight((acc, v) => { seen = seen + v + ","; if (v === 5) xs.push(9); return acc + v; }, 0);
console.log(seen, xs.length, r);

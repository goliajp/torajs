// filter over number[] where the replaced push shortens this directly
Array.prototype.push = function (this: number[]): number { this.length = 1; return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const ys = xs.filter((v) => { seen = seen + v + ","; if (v === 2) xs.push(9); return true; });
console.log(seen, xs.length, ys.length, ys.join("+"));

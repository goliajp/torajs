(Array.prototype as any).shift = function (this: number[]): number { this.length = 1; return 0; };
const xs: number[] = [1, 2, 3, 4, 5];
function g(i: number): number { if (i === 2) xs.shift(); return 0; }
let s = 0;
for (let i = 0; i < xs.length; i++) { s = s + g(i); s = s + xs[i] * 10; }
console.log(s, xs.length);

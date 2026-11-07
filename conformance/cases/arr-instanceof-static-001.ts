// a program that never re-parents an array: instanceof answers from
// the type, and an out-of-range read or `in` walks Array.prototype

const xs = [1, 2, 3];
const e: any[] = ["a"];
console.log(xs instanceof Array, xs instanceof Object, e instanceof Array, e instanceof Date);
let j = 5;
console.log(xs[5], xs[j], 5 in xs, 1 in xs, xs[1], "length" in xs);
const ys = [1, , 3];
console.log(ys[1], 1 in ys, ys.length);

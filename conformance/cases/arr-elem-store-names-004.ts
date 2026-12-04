// `push` with more than four items whose last one is undefined, read from
// an untyped value or out of range: reduce, filter and forEach see that
// element as undefined, not as a number
const u: any = JSON.parse("[null]")[1];
const q: number[] = [4];
q.push(1, 2, 3, 4, u);
console.log(q.length);
console.log(q.reduce((acc, x) => acc + (x === undefined ? 100 : x), 0));
console.log(q.filter((x) => x === undefined).length);
q.forEach((x) => console.log(typeof x));
const zs: number[] = [1];
const r: number[] = [];
r.push(1, 2, 3, 4, 5, zs[7]);
r.forEach((x) => console.log("r", typeof x));

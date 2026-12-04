// `unshift` with more than four items whose last ones come from an untyped
// value (a number and an undefined) or an out-of-range read: callbacks see
// the undefined element as undefined
const j: any = JSON.parse("[7.5]");
const zs: number[] = [1];
const q: number[] = [9];
q.unshift(1, 2, 3, 4, j[0], j[3]);
console.log(q.length, q[4], q[5]);
console.log(q.reduce((acc, x) => acc + (x === undefined ? 100 : x), 0));
q.forEach((x) => console.log(typeof x));
const w: number[] = [];
w.unshift(0, 0, 0, 0, zs[5]);
console.log(w.some((x) => x === undefined));

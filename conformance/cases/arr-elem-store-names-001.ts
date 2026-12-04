// an array rebound to its own `with` product, whose new element is an
// out-of-range read: reduce, filter and forEach see that element as
// undefined, not as a number
let q: number[] = [4, 5, 6];
const zs: number[] = [1];
q = q.with(0, zs[7]);
console.log(q.reduce((acc, x) => acc + (x === undefined ? 100 : x), 0));
console.log(q.filter((x) => x === undefined).length);
q.forEach((x) => console.log(typeof x));
const t = [7, 8].toSpliced(1, 0, zs[3]);
t.forEach((x) => console.log("ts", typeof x));

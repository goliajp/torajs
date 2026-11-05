// A write through an assertion is checked against the outermost
// asserted type, as tsc checks it, and stores the value as it is
// (§13.15.2 converts nothing). `(k as unknown as number) = 5` takes a
// number whatever `k` is; the value lands in `k` even when it does not
// fit `k`'s own type.
let s: string = "a";
(s as unknown as number) = 5;
console.log(s, typeof s);

let t = "b";
(t as unknown as number) = 7;
console.log(t, typeof t);

let k: any = "x";
(k as number) = 2;
console.log(k + 1);

let n = 1;
(n as number) = n * 10;
console.log(n);

const o: { v: any } = { v: "p" };
(o.v as number) = 3;
console.log(o.v, typeof o.v);

let m: string = "c";
[m as unknown as number] = [8];
console.log(m, typeof m);

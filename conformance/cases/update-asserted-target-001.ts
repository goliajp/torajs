// `(k as any)++` steps the value `k` holds (§13.4.4.1: ToNumeric, then
// add one) and stores the number, whatever `k` was declared as.
let k: string = "5";
console.log((k as any)++, typeof k, k);
console.log((k as any)--, k);
console.log(++(k as any), k);

let o: { a: number } = { a: 1 };
console.log((o as any)++, typeof o, o);

let t = "7";
console.log(--(t as any), typeof t);

let u: string = "3";
console.log((u as unknown as number)++, typeof u, u);

function local(): void {
  let s: string = "41";
  (s as any)++;
  console.log(s, typeof s);
  let b: boolean = true;
  ++(b as any);
  console.log(b, typeof b);
  let p = { v: 1 };
  console.log(--(p as any), typeof p);
}
local();

let g: string = "9";
function bumpG(): void {
  (g as any)++;
}
bumpG();
bumpG();
console.log(g, typeof g);

let c: string = "x";
const step = () => (c as any)--;
console.log(step(), c, typeof c);

let n: number = 1;
(n as any)++;
(n as unknown as number)++;
console.log(n);

let big: bigint = 5n;
(big as any)--;
console.log(big, typeof big);

let w: string = "2";
w = w + "0";
(w as any)++;
console.log(w);

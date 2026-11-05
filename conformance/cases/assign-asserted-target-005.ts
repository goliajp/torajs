// Object destructuring targets under `as`, `!` and `satisfies`, nested
// patterns included; `satisfies` never changes the target either.

let a = 0, b = "", c = false;
const src = { p: 1, q: { r: "two" }, s: true };
({ p: a as any, q: { r: b as any }, s: c! } = src);
console.log(a, b, c);

let j = 5;
({ v: j as any } = { v: true });
console.log(j, typeof j);

const t: { m: number } = { m: 0 };
({ m: t.m as number } = { m: 9 });
console.log(t.m);

let k: number = 1;
(k satisfies number) = 3;
(k satisfies number) += 2;
(k satisfies number)++;
console.log(k);

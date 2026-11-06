// `(o.s as any)++` on a `string` or `boolean` property of an object
// literal: tsc checks the operand at the asserted type, and §13.4.2.1 -
// §13.4.5.1 run ToNumeric on what the property holds and stores the number.
// The other properties keep their types.
const o = { s: "5", n: 1, tag: "o" };
console.log((o.s as any)++, o.s, typeof o.s);
console.log(++(o.s as any), o.s);
console.log(--(o.s as any), o.s);
console.log((o.s as any)--, o.s);
console.log(o.n + 1, o.tag.toUpperCase());

let p = { flag: true, label: "p" };
(p.flag as any)++;
console.log(p.flag, typeof p.flag, p.label);

const q = { s: "x" };
(q.s as any)++;
console.log(q.s, Number.isNaN(q.s));

const r = { s: "2" };
for (let i = 0; i < 4; i++) {
  (r.s as unknown as number)++;
}
console.log(r.s, JSON.stringify(r));

function bump(): void {
  const local = { count: "10", other: "keep" };
  --(local.count as any);
  console.log(local.count, local.other.length);
}
bump();

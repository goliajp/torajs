// A write through the any lane stores the value it is given
// (§10.1.9.2 OrdinarySetWithOwnDescriptor); a `bigint` member a
// program writes that way reads back whatever was written, the same
// as a `number`, `string` or `boolean` member.

class F {
  n: bigint = 1n;
  m: bigint = 2n;
}
const f = new F();
(f as any).n = "x";
console.log(f.n, typeof f.n);
console.log(f.m + 1n, typeof f.m);
const o: any = f;
o.m = 5n;
console.log(f.m * 2n);

const p: { b: bigint } = { b: 7n };
(p as any).b = 3;
console.log(p.b, typeof p.b);

const q: { b: bigint | undefined } = { b: undefined };
(q as any).b = false;
console.log(q.b, typeof q.b);

// a literal's closure member lowered to another signature than the
// declared one keeps the declared layout: every other member is
// stored the way the interface reads it
interface N { m: (x?: number) => number; n: number | undefined }
interface L { m(x?: number): number; n: number | null }
interface S { m(x?: number): number; s: string | undefined; b: boolean | undefined; o: { k: number } | undefined }
const f = (x?: number) => (x ?? 0) + 1;
const n1: N = { m: f, n: 2.5 };
const n2: N = { m: f, n: 3 };
const n3: N = { m: f, n: undefined };
console.log(n1.n, n2.n, n3.n, n1.m(), n2.m(4) + 1);
function showN(i: N) { console.log(i.n, i.m(), i.m(4)) }
showN(n1);
showN({ m: f, n: 7 });
const l1: L = { m: f, n: 2 };
const l2: L = { m: f, n: null };
console.log(l1.n, l2.n, l1.m(1));
const s1: S = { m: f, s: "hi", b: true, o: { k: 7 } };
const s2: S = { m: f, s: undefined, b: undefined, o: undefined };
console.log(s1.s, s1.b, s1.o?.k, s1.m(0));
console.log(s2.s, s2.b, s2.o, s2.m(2));
function showS(i: S) { return [i.s, i.b, i.o] }
console.log(showS(s1), showS(s2));

// a literal holding a closure in a method member stores the other
// members the way the interface reads them
interface I { m(x?: number): number; n: number | undefined }
const f = (x?: number) => (x ?? 0) + 1;
const o: I = { m: f, n: 2 };
console.log(o.n, o.m(5));
const p: I = { m: f, n: undefined };
console.log(p.n, p.m(1));

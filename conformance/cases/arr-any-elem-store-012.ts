// an any value stored by fill, splice or push into an array whose
// element is a bigint, an array, a union, a Map or a nullable object:
// the element keeps the value as given
function src(k: number): any {
  const t: any[] = [null, undefined, "3", 5n, [9], "x"];
  return t[k];
}
function fb(c: bigint[], v: any) { c.fill(v, 1); c.push(v); c.splice(0, 0, v); }
const c: bigint[] = [1n, 2n];
fb(c, src(2));
console.log(c.length, typeof c[0], c[0], typeof c[2], c[3]);
function fr(b: number[][], v: any) { b.fill(v, 1); b.push(v); }
const b: number[][] = [[1], [2]];
fr(b, src(2));
console.log(b.length, b[0][0], b[1], typeof b[1], b[2]);
function fu(u: (number | string)[], v: any) { u.fill(v, 1); u.push(v); }
const u: (number | string)[] = [1, "a"];
fu(u, src(3));
console.log(u.length, typeof u[1], u[2]);
function fm(ms: Map<string, number>[], v: any) { ms.splice(1, 0, v); }
const ms: Map<string, number>[] = [new Map()];
fm(ms, src(5));
console.log(ms.length, ms[1], typeof ms[1]);
type P = { x: number };
function fp(ps: (P | null)[], v: any) { ps.fill(v); ps.push(v); }
const ps: (P | null)[] = [{ x: 1 }, null];
fp(ps, src(2));
console.log(ps.length, ps[0], typeof ps[2]);
function fs(ss: string[][], v: any) { ss.splice(0, 1, v); ss[1] = v; }
const ss: string[][] = [["a"], ["b"]];
fs(ss, src(0));
console.log(ss.length, ss[0], ss[1]);

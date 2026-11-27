// A typed value asserted to `any` (or `unknown`) and stored into an
// array-typed binding is that value itself: `x as any` converts
// nothing, under a conditional, `||`, a comma, or stored back into an
// existing binding from a catch.
const xs = [1, 2, 3];

let k: number[] = xs as any;
k[0] = 9;
k.push(4);
console.log(xs[0], xs.length, k === xs);

const on = xs.length > 1;
const ys = [7];
let t: number[] = on ? (xs as any) : ys;
let o: number[] = (xs as any) || ys;
let s: number[] = (0, xs as any);
t[1] = 20;
o[2] = 30;
s[3] = 40;
console.log(xs.join(","), t === xs, o === xs, s === xs);

let keep: number[] = [];
try { throw xs; } catch (e) { keep = e as any; }
keep[0] = 5;
console.log(xs[0], keep === xs);

let kept: number[] = [];
try { throw xs; } catch (e) { kept = e as unknown as any; }
kept.push(6);
console.log(xs.length, kept === xs);

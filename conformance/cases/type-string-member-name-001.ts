// An interface member may be named by a string or numeric literal (TS
// §3.9.2 PropertyName): optional, readonly and method members too. A
// numeric name is its ToString, so `1` and `"1"` are one member.
interface P { a: number }
interface W {
  "x:y": number;
  t: P;
  'k-1'?: string;
  readonly "r o": boolean;
  1: number;
  "m"(x: number): number;
}
const w: W = { "x:y": 3, t: { a: 4 }, "r o": true, 1: 7, m(x: number) { return x * 2; } };
console.log(w["x:y"], w.t.a, w["k-1"], w["r o"], w[1], w["1"], w.m(5), w["m"](6));
const { "x:y": v, t } = w;
console.log(v + t.a);
w["x:y"] = 10;
console.log(w["x:y"] + 1);
function f(o: W): number { return o["x:y"] + o[1]; }
console.log(f(w));
console.log(f({ "x:y": 1, t: { a: 0 }, "k-1": "set", "r o": false, 1: 2, m: (x: number) => x }));

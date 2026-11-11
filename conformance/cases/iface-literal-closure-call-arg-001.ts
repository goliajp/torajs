// an object literal passed to a closure / function-pointer call is
// laid out as the parameter's declared type
interface I { n: number | undefined; m(x?: number): number }
interface K { n?: number; m(x?: number): number }
const f = (x?: number) => (x ?? 0) + 1;
const g = (i: I) => i.n;
console.log(g({ m: f, n: 5 }), g({ m: f, n: undefined }));
function h(i: I) { return i.n }
console.log(h({ m: f, n: 6 }));
const k = function (i: I) { return i.n };
console.log(k({ m: f, n: 7 }));
const p = (i: K) => i.n;
console.log(p({ m: f }), p({ m: f, n: 8 }));
const cbs: ((i: I) => number | undefined)[] = [g, h];
for (const cb of cbs) console.log(cb({ m: f, n: 9 }));

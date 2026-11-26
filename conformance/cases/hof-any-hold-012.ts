// reduce whose callback overwrites the any[] slot it was handed, with more reuse
function mk(i: number): any { return { v: "v" + i }; }
const xs: any[] = [];
for (let i = 0; i < 5; i++) xs.push(mk(i));
const junk: any[] = [];
function churn(t: number): void { for (let k = 0; k < 64; k++) junk.push({ v: "x" + t + k }); }
function cut(a: any[]): void { a.length = 1; }
const out: string[] = [];
const s = xs.reduce((acc: string, e: any, i: number) => { xs[i] = mk(100 + i); churn(i); return acc + e.v + "|" + e.v.length + ","; }, ""); console.log(s, xs.length);

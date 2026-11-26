// some whose predicate shortens an any[] source, then reads its parameter, with more reuse
function mk(i: number): any { return { v: "v" + i }; }
const xs: any[] = [];
for (let i = 0; i < 5; i++) xs.push(mk(i));
const junk: any[] = [];
function churn(t: number): void { for (let k = 0; k < 64; k++) junk.push({ v: "x" + t + k }); }
function cut(a: any[]): void { a.length = 1; }
const out: string[] = [];
const r = xs.some((e: any, i: number) => { if (i === 1) { cut(xs); churn(i); } out.push(e.v + "|" + e.v.length); return false; }); console.log(r, out.join(","), xs.length);

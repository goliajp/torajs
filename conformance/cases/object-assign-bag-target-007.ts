// a function a call returns, written as any, is the target of Object.assign:
// the function keeps its own reference through every call
function f(x: number) { return x + 1; }
function mk(): (x: number) => number { return f; }
function mk2(): typeof f { return f; }
const r: any = Object.assign(mk() as any, { k: 1 });
const r2: any = Object.assign(mk2() as any, { k: 2 });
const r3: any = Object.assign((0, f) as any, { k: 3 });
console.log(r.k, r2.k, r3.k, f(1), (f as any).k);
for (let i = 0; i < 100000; i++) { const q: any = Object.assign(mk2() as any, { k: i }); if (i == 99999) console.log(q.k, f(2)); }

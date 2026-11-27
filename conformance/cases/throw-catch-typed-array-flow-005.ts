// a `catch (e: number[])` binding holds the thrown array itself; stored in an object field
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
const xs = [7, 8, 9];
try { throw xs; } catch (e: number[]) { const o = { v: e }; console.log("objfield", tot(o.v), o.v[2] * 2); }

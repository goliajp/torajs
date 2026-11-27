// a `catch (e: number[])` binding holds the thrown array itself; stored in a class field
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
class H { v: number[]; constructor(v: number[]) { this.v = v; } }
const xs = [7, 8, 9];
try { throw xs; } catch (e: number[]) { const h = new H(e); console.log("clsfield", tot(h.v), h.v[2] * 2); }

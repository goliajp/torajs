// a `catch (e: number[])` binding holds the thrown array itself; returned and printed
function g(xs: number[]): number[] { try { throw xs; } catch (e: number[]) { return e; } }
console.log(g([7, 8, 9]));
const r = g([7, 8, 9]);
console.log(r[0] + r[1] + r[2]);

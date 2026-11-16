// An object literal storing an undefined object into an any field stores
// undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
type Box = { v: any };
const o = mko(no); const r: Box = { v: o }; const l = mko(!no); const r2: Box = { v: l }; const n = mkon(no); const r3: Box = { v: n };
console.log("RESULT", show(r.v), typeof r.v, r.v === undefined, show(r2.v), show(r3.v));

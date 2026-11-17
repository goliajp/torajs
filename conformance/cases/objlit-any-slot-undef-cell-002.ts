// An object literal storing an undefined object into a union field that
// admits numbers stores undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
type Box = { v: Foo | number | undefined };
const o = mko(no); const r: Box = { v: o };
console.log("RESULT", show(r.v), r.v === undefined);

// An undefined object or promise cast to any and stored into a field is
// undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
const o = mko(no); const r = { v: o as any }; const p = mk(no); const r2 = { v: p as any };
console.log("RESULT", show(r.v), show(r2.v), JSON.stringify(r));

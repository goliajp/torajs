// A null object stored into an any field stays null.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
type Box = { v: any };
const n = mkon(no); const r: Box = { v: n as any }; const r2: Box = { v: n };
const b: Foo | null = r.v;
console.log("RESULT", show(r.v), show(r2.v), JSON.stringify(r), b === null, typeof b);

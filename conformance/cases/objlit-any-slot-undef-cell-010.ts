// Reading an absent optional field or an undefined promise field through
// any reads undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
type T = { p?: Foo; q?: Promise<number> };
const t: T = {}; const a: any = t;
const u: { q: Promise<number> | undefined } = { q: mk(no) }; const b: any = u;
console.log("RESULT", show(a.p), show(a.q), show(b.q), typeof b.q);

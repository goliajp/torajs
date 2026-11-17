// A step-shaped object whose value is an undefined promise read through
// any reads undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
function step(p: Promise<number> | undefined) { const h = p; return { value: h as number | undefined, done: false }; }
const r: any = step(mk(no));
console.log("RESULT", show(r.value), typeof r.value);

// A generator of any yields undefined and null objects as themselves.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
function* g(): Generator<any> { yield mko(no); yield mko(!no); yield mkon(no); }
const out: string[] = []; for (const v of g()) out.push(show(v)); console.log("RESULT", out.join(","));

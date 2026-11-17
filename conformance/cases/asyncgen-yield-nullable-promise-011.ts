// An async generator of any yields undefined for an undefined promise or
// object.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
async function* g(): AsyncGenerator<any> { yield mk(no); yield mko(no); yield mk(!no); }
(async () => { const out: string[] = []; for await (const v of g()) out.push(show(v)); console.log("RESULT", out.join(",")); })();

// An async generator without a declared type yields undefined for an
// undefined promise and for an element read past the end.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function mkon(c: boolean): Foo | null { return c ? new Foo(2) : null; }
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : typeof v; }
const ps: Promise<number>[] = [Promise.resolve(1)]; const i = no ? 0 : 1;
async function* g() { yield mk(no); yield ps[i]; yield mk(!no); }
(async () => { const out: string[] = []; for await (const v of g()) out.push(show(v)); console.log("RESULT", out.join(",")); })();

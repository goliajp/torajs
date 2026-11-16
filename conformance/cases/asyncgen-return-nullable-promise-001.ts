// An async generator's yielded and returned nullable promises read back
// through next() as undefined or the settled value.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function mkn(c: boolean): Promise<number> | null { return c ? Promise.resolve(7) : null; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : String(v); }
async function* g(): AsyncGenerator<number | undefined> { yield mk(no); return mk(!no); }
(async () => { const it = g(); const a = await it.next(); const b = await it.next(); console.log("RESULT", show(a.value), a.done, show(b.value), b.done); })();

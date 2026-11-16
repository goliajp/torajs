// An async generator whose yield type is a nullable number yields promises
// that may be undefined: each undefined one reaches the consumer as undefined.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function mkn(c: boolean): Promise<number> | null { return c ? Promise.resolve(7) : null; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : String(v); }
async function* g(): AsyncGenerator<number | undefined> { yield mk(no); yield mk(!no); const p: Promise<number> | undefined = mk(no); yield p; }
(async () => { const out: string[] = []; for await (const v of g()) out.push(show(v)); console.log("RESULT", out.join(",")); })();

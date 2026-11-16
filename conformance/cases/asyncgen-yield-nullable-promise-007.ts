// Yielding a binding holding a live promise yields its settled value.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : String(v); }
async function drive(g: any) { const out: string[] = []; for await (const v of g) out.push(show(v)); console.log("RESULT", out.join(",")); }
async function* g(): AsyncGenerator<number | undefined> { const p: Promise<number> | undefined = mk(!no); yield p; } drive(g());

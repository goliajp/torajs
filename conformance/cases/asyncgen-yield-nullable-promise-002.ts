// Live, undefined and null nullable promises yielded from one async
// generator each settle to the value the consumer expects.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function mkn(c: boolean): Promise<number> | null { return c ? Promise.resolve(7) : null; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : String(v); }
async function* g(): AsyncGenerator<number | undefined | null> { const p = mk(no); yield p; yield mk(!no); yield mkn(no); const q: Promise<number> | undefined = mk(!no); yield q; }
(async () => { const out: string[] = []; for await (const v of g()) out.push(show(v)); console.log("RESULT", out.join(",")); })();

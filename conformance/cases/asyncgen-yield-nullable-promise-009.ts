// Delegating to an array of nullable promises yields each settled value.
const no = Date.now() < 0;
function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function mkn(c: boolean): Promise<number> | null { return c ? Promise.resolve(7) : null; }
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : String(v); }
const ps: (Promise<number> | undefined)[] = [mk(no), mk(!no)];
async function* g(): AsyncGenerator<number | undefined> { yield* ps; }
(async () => { const out: string[] = []; for await (const v of g()) out.push(show(v)); console.log("RESULT", out.join(",")); })();

// Yielding an array element read past the end yields undefined.
const no = Date.now() < 0;
function show(v: any): string { return v === undefined ? "undef" : v === null ? "null" : String(v); }
function en(e: any): string { return e instanceof TypeError ? "TypeError" : "other:" + String(e); }
const ps: Promise<number>[] = [Promise.resolve(1)];
const i = no ? 0 : 1;
async function* g(): AsyncGenerator<number | undefined> { yield ps[i]; yield ps[0]; }
(async () => { const out: string[] = []; for await (const v of g()) out.push(show(v)); console.log("RESULT", out.join(",")); })();

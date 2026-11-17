// pipeThrough with a signal that aborts while the source is still unlocked by another reader
const ac = new AbortController();
const src = new ReadableStream({ cancel(r: any) { console.log("source cancel", r.name); } });
const ts = new TransformStream({ cancel(r: any) { console.log("ts cancel", r.name); } });
const out = src.pipeThrough(ts, { signal: ac.signal });
console.log("locked", src.locked, ts.writable.locked);
out.getReader().closed.catch((e: any) => console.log("out closed", e.name));
ac.abort();
const ac2 = new AbortController();
ac2.abort();
const src2 = new ReadableStream({ cancel(r: any) { console.log("source2 cancel", r.name); } });
src2.pipeThrough(new TransformStream(), { signal: ac2.signal }).getReader().closed.catch((e: any) => console.log("out2 closed", e.name));

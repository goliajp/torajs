// pipeThrough follows an abort signal through the transform stream to
// the source; a signal that is not an AbortSignal is a TypeError
const ac = new AbortController();
let n = 0;
const src = new ReadableStream({
  pull(c: any) { n++; if (n <= 2) { c.enqueue("c" + n); } else { setTimeout(() => ac.abort(), 0); } },
  cancel(r: any) { console.log("source cancel", r.name); },
}, { highWaterMark: 0 });
const ts = new TransformStream({ cancel(r: any) { console.log("ts cancel", r.name); } });
const out = src.pipeThrough(ts, { signal: ac.signal });
const r = out.getReader();
const pump = (): void => {
  r.read().then((v: any) => { console.log("read", v.value, v.done); if (!v.done) { pump(); } }, (e: any) => console.log("read err", e.name));
};
pump();
try { src.pipeThrough(new TransformStream(), { signal: 1 } as any); } catch (e: any) { console.log("bad signal", e.name); }

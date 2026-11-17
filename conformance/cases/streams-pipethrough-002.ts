// pipeThrough: an erroring source cancels the transform, and
// preventClose leaves the writable side open
const bad = new ReadableStream({ start(c: any) { c.enqueue(1); c.error(new Error("src broke")); } });
const ts = new TransformStream({ cancel(r: any) { console.log("ts cancel", r.message); } });
const out = bad.pipeThrough(ts);
out.getReader().read().then((v: any) => console.log("r1", v.value), (e: any) => console.log("r1 err", e.message));
const keep = new TransformStream();
const s2 = new ReadableStream({ start(c: any) { c.enqueue("k"); c.close(); } });
const o2 = s2.pipeThrough(keep, { preventClose: true });
const r2 = o2.getReader();
r2.read().then((v: any) => {
  console.log("k", v.value);
  setTimeout(() => console.log("writable still open", keep.writable.locked), 0);
});

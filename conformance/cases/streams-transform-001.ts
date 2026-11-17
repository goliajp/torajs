// TransformStream: the identity transform, and a transformer's start,
// transform and flush, with the class's shape and toStringTag
const id = new TransformStream();
console.log(typeof TransformStream, TransformStream.length, Object.prototype.toString.call(id));
console.log(id.readable instanceof ReadableStream, id.writable instanceof WritableStream, id.readable === id.readable);
const iw = id.writable.getWriter();
iw.write("x");
iw.close();
id.readable.getReader().read().then((v: any) => console.log("identity", v.value, v.done));
const ts = new TransformStream({
  start(c: any) { console.log("start", c.desiredSize, Object.prototype.toString.call(c)); },
  transform(chunk: any, c: any) { c.enqueue(String(chunk).toUpperCase()); },
  flush(c: any) { c.enqueue("!"); console.log("flush"); },
});
const w = ts.writable.getWriter();
const r = ts.readable.getReader();
w.write("a");
w.write("b");
w.close().then(() => console.log("closed w"));
const pump = (): void => {
  r.read().then((v: any) => {
    console.log("read", v.done, v.value);
    if (!v.done) { pump(); }
  });
};
pump();

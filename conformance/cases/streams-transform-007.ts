// the readable strategy's size throws inside enqueue (default controller enqueue step 5)
const ts = new TransformStream({
  transform(x: any, c: any) {
    try { c.enqueue(x); } catch (e: any) { console.log("enqueue threw", e.message); throw e; }
  },
}, undefined, { highWaterMark: 4, size() { throw new Error("size boom"); } });
const w = ts.writable.getWriter();
w.write("a").then(() => console.log("write ok"), (e: any) => console.log("write err", e.message));
ts.readable.getReader().closed.catch((e: any) => console.log("readable closed", e.message));
w.closed.catch((e: any) => console.log("writable closed", e.message));

// readable.cancel while a write waits on backpressure (sink write step 3)
const ts = new TransformStream({ transform(x: any, c: any) { console.log("transform", x); c.enqueue(x); } });
const w = ts.writable.getWriter();
w.write("a").then(() => console.log("write ok"), (e: any) => console.log("write err", e));
ts.readable.cancel("gone").then(() => console.log("cancel ok"));
w.closed.catch((e: any) => console.log("writable closed", e));

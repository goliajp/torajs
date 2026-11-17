// the identity transform (no transformer.transform) turns a throwing
// readable size into a rejected write, erroring both sides
const ts = new TransformStream({}, undefined, { highWaterMark: 4, size() { throw new Error("size boom"); } });
const w = ts.writable.getWriter();
w.write("a").then(() => console.log("write ok"), (e: any) => console.log("write err", e.message));
ts.readable.getReader().closed.catch((e: any) => console.log("readable closed", e.message));
w.closed.catch((e: any) => console.log("writable closed", e.message));
w.write("b").then(() => console.log("write2 ok"), (e: any) => console.log("write2 err", e.message));

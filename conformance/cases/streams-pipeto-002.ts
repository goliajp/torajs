// A source that errors while piping aborts the destination with its
// error and rejects the pipe; with preventAbort the destination stays
// writable. A source already errored when the pipe starts does the
// same at once.
const boom = new Error("boom");
let c1: any = null;
const rs1 = new ReadableStream({
  start(c: any) {
    c1 = c;
    c.enqueue("x");
  },
});
const ws1 = new WritableStream({
  write(chunk: any) {
    console.log("ws1 write", chunk);
  },
  abort(r: any) {
    console.log("ws1 abort", r === boom);
  },
  close() {
    console.log("ws1 close");
  },
});
rs1.pipeTo(ws1).catch((e: any) => console.log("p1 rejected", e === boom, ws1.locked));
setTimeout(() => {
  c1.error(boom);
}, 1);
let c2: any = null;
const rs2 = new ReadableStream({
  start(c: any) {
    c2 = c;
  },
});
const ws2 = new WritableStream({
  abort(r: any) {
    console.log("ws2 abort");
  },
});
rs2.pipeTo(ws2, { preventAbort: true }).catch((e: any) => {
  console.log("p2 rejected", e === boom, ws2.locked);
  const w = ws2.getWriter();
  w.write("still").then(() => console.log("ws2 still writable"));
});
setTimeout(() => c2.error(boom), 2);
const rs3 = new ReadableStream({
  start(c: any) {
    c.error(boom);
  },
});
const ws3 = new WritableStream({
  abort(r: any) {
    console.log("ws3 abort", r === boom);
  },
});
rs3.pipeTo(ws3).catch((e: any) => console.log("p3 rejected", e === boom));

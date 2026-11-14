// Aborting with preventAbort leaves the destination writable, and with
// preventCancel leaves the source readable; the pipe still rejects with
// the reason. Aborting after the pipe finished changes nothing.
const ac1 = new AbortController();
const rs1 = new ReadableStream({
  pull(c: any) {},
  cancel(r: any) {
    console.log("rs1 cancel", r.name);
  },
});
const ws1 = new WritableStream({
  abort(r: any) {
    console.log("ws1 abort");
  },
});
rs1.pipeTo(ws1, { signal: ac1.signal, preventAbort: true }).catch((e: any) => {
  console.log("p1 rejected", e.name, ws1.locked);
  ws1
    .getWriter()
    .write("ok")
    .then(() => console.log("ws1 still writable"));
});
const ac2 = new AbortController();
let c2: any = null;
const rs2 = new ReadableStream({
  start(c: any) {
    c2 = c;
  },
  cancel(r: any) {
    console.log("rs2 cancel");
  },
});
const ws2 = new WritableStream({
  abort(r: any) {
    console.log("ws2 abort", r);
  },
});
rs2.pipeTo(ws2, { signal: ac2.signal, preventCancel: true }).catch((e: any) => {
  console.log("p2 rejected", e, rs2.locked);
  c2.enqueue("kept");
  rs2
    .getReader()
    .read()
    .then((r: any) => console.log("rs2 read", r.value));
});
const ac3 = new AbortController();
const rs3 = new ReadableStream({
  start(c: any) {
    c.close();
  },
});
const ws3 = new WritableStream({
  close() {
    console.log("ws3 close");
  },
});
rs3.pipeTo(ws3, { signal: ac3.signal }).then(() => {
  console.log("p3 done");
  ac3.abort();
  console.log("p3 after abort", ac3.signal.aborted, rs3.locked, ws3.locked);
});
setTimeout(() => {
  ac1.abort();
  ac2.abort("why");
}, 1);

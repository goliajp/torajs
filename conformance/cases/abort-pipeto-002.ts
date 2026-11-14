// A signal already aborted when the pipe starts: the pipe aborts the
// destination and cancels the source at once, writes nothing, and
// rejects with the signal's reason, here one of the program's own.
// A WritableStream's abort aborts its controller's signal, whether the
// signal was read before the abort or only after it.
const ac = new AbortController();
ac.abort("stop");
const rs = new ReadableStream({
  start(c: any) {
    c.enqueue("never");
  },
  cancel(r: any) {
    console.log("source cancel", r);
  },
});
const ws = new WritableStream({
  write(chunk: any) {
    console.log("write", chunk);
  },
  abort(r: any) {
    console.log("sink abort", r);
  },
});
rs.pipeTo(ws, { signal: ac.signal }).then(
  () => console.log("resolved"),
  (e: any) => console.log("rejected", e, rs.locked, ws.locked),
);
console.log("piping", rs.locked, ws.locked);
let wc: any = null;
const ws2 = new WritableStream({
  start(c: any) {
    wc = c;
  },
});
console.log("signal before", wc.signal.aborted);
ws2.abort("r2").then(() => console.log("signal after", wc.signal.aborted, wc.signal.reason));
let wc3: any = null;
const ws3 = new WritableStream({
  start(c: any) {
    wc3 = c;
  },
});
ws3.abort("r3").then(() => console.log("signal read late", wc3.signal.aborted, wc3.signal.reason));

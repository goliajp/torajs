// Aborting a pipe's signal mid-stream: once every chunk read so far is
// written, the pipe aborts the destination and cancels the source with
// the signal's reason, then rejects with it and unlocks both streams.
const ac = new AbortController();
let n = 0;
const rs = new ReadableStream<string>({
  pull(c) {
    n++;
    if (n <= 2) {
      c.enqueue("chunk" + n);
    } else {
      setTimeout(() => ac.abort(), 0);
    }
  },
  cancel(reason) {
    console.log("source cancel", reason.name, reason === ac.signal.reason);
  },
});
const ws = new WritableStream<string>({
  write(chunk) {
    console.log("write", chunk);
  },
  close() {
    console.log("sink close");
  },
  abort(reason) {
    console.log("sink abort", reason.name, reason === ac.signal.reason);
  },
});
rs.pipeTo(ws, { signal: ac.signal }).then(
  () => console.log("resolved"),
  (e) => {
    console.log("rejected", e.name, e.message, e === ac.signal.reason);
    console.log(rs.locked, ws.locked);
  },
);

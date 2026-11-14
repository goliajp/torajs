// A ReadableStream whose start enqueues every chunk and closes: a
// default reader reads them in order, then done, and its closed
// promise fulfils; the stream stays locked until the lock is released.
// The stream type is written without its type argument.
const rs = new ReadableStream({
  start(c: any) {
    console.log("start", c.desiredSize);
    c.enqueue("a");
    c.enqueue(2);
    console.log("queued", c.desiredSize);
    c.enqueue({ k: 3 });
    c.close();
  },
});
console.log("locked", rs.locked);
const r = rs.getReader();
console.log("locked", rs.locked);
r.closed.then(() => console.log("closed"));
function next(rs: ReadableStream, r: ReadableStreamDefaultReader): void {
  r.read().then((res: any) => {
    if (res.done) {
      console.log("done", res.value);
      r.releaseLock();
      console.log("locked", rs.locked);
      r.read().then(
        () => console.log("read after release ok"),
        (e: any) => console.log("read after release", e instanceof TypeError),
      );
      return;
    }
    console.log("value", typeof res.value === "object" ? res.value.k : res.value);
    next(rs, r);
  });
}
next(rs, r);

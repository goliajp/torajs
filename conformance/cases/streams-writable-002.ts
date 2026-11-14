// A sink whose write rejects errors the stream: the queued writes and
// the close reject with that error, as do ready and closed. abort()
// during an in-flight write waits for it, then calls the sink's abort.
const boom = new Error("boom");
const ws1 = new WritableStream({
  write(chunk: any) {
    console.log("ws1 write", chunk);
    if (chunk === 2) {
      return Promise.reject(boom);
    }
    return undefined;
  },
  close() {
    console.log("ws1 close");
  },
  abort(r: any) {
    console.log("ws1 abort", r);
  },
});
const w1 = ws1.getWriter();
w1.write(1).then(() => console.log("ws1 w1 ok"));
w1.write(2).catch((e: any) => console.log("ws1 w2", e === boom));
w1.write(3).catch((e: any) => console.log("ws1 w3", e === boom));
w1.close().catch((e: any) => console.log("ws1 close rejected", e === boom));
w1.closed.catch((e: any) => console.log("ws1 closed", e === boom));
setTimeout(() => {
  console.log("ws1 desiredSize", w1.desiredSize);
  w1.ready.catch((e: any) => console.log("ws1 ready", e === boom));
  w1.write(4).catch((e: any) => console.log("ws1 w4", e === boom));
  const gate: any = Promise.withResolvers();
  const ws2 = new WritableStream({
    write(chunk: any) {
      console.log("ws2 write", chunk);
      return gate.promise;
    },
    abort(r: any) {
      console.log("ws2 sink abort", r);
    },
  });
  const w2 = ws2.getWriter();
  w2.write("x").then(() => console.log("ws2 write done"));
  w2.write("y").catch((e: any) => console.log("ws2 y", e));
  setTimeout(() => {
    w2.abort("stop").then(() => console.log("ws2 abort done"));
    console.log("ws2 desiredSize", w2.desiredSize);
    w2.closed.catch((e: any) => console.log("ws2 closed", e));
    w2.abort("again").then(() => console.log("ws2 second abort done"));
    setTimeout(() => {
      console.log("ws2 release");
      const f: any = gate.resolve;
      f();
    }, 1);
  }, 1);
}, 5);

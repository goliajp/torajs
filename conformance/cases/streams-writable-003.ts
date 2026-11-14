// A closing or closed stream refuses writes; a locked stream refuses
// its own abort, close and a second writer; a released writer rejects
// its methods; a sink type is a RangeError; abort on a closed stream
// resolves; the classes as values.
const ws = new WritableStream({
  write(c: any) {
    console.log("write", c);
  },
});
const w = ws.getWriter();
try {
  ws.getWriter();
} catch (e: any) {
  console.log("second writer", e instanceof TypeError);
}
ws.abort("x").catch((e: any) => console.log("locked abort", e instanceof TypeError));
ws.close().catch((e: any) => console.log("locked close", e instanceof TypeError));
w.write("a");
w.close().then(() => console.log("closed"));
w.write("b").catch((e: any) => console.log("write after close", e instanceof TypeError));
w.close().catch((e: any) => console.log("close twice", e instanceof TypeError));
w.closed.then(() => {
  console.log("writer closed", w.desiredSize);
  w.releaseLock();
  console.log("locked", ws.locked);
  w.closed.catch((e: any) => console.log("closed after release", e instanceof TypeError));
  w.write("c").catch((e: any) => console.log("write after release", e instanceof TypeError));
  try {
    console.log(w.desiredSize);
  } catch (e: any) {
    console.log("desiredSize after release", e instanceof TypeError);
  }
  ws.abort("late").then((v: any) => console.log("abort closed", v));
  const w2 = ws.getWriter();
  w2.closed.then(() => console.log("w2 closed"));
  w2.write("d").catch((e: any) => console.log("w2 write", e instanceof TypeError));
});
try {
  new WritableStream({ type: "bytes" } as any);
} catch (e: any) {
  console.log("sink type", e instanceof RangeError);
}
try {
  new WritableStream({ write: 1 } as any);
} catch (e: any) {
  console.log("write not callable", e instanceof TypeError);
}
console.log(typeof WritableStream, Object.prototype.toString.call(ws), Object.prototype.toString.call(w));
let ctl: any = null;
new WritableStream({
  start(c: any) {
    ctl = c;
  },
});
console.log(Object.prototype.toString.call(ctl), ctl instanceof WritableStreamDefaultController);
console.log(w instanceof WritableStreamDefaultWriter, ws instanceof WritableStream);
try {
  new (WritableStreamDefaultController as any)();
} catch (e: any) {
  console.log("controller ctor", e instanceof TypeError);
}

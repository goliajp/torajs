// Sequential writes through a default writer: the sink sees each chunk
// after the previous write settles, desiredSize and ready follow the
// high-water mark, and close resolves after the sink's close.
const ws = new WritableStream(
  {
    start(c: any) {
      console.log("start", Object.prototype.toString.call(c));
    },
    write(chunk: any, c: any) {
      console.log("write", chunk, typeof c.error);
      return new Promise((res: any) => setTimeout(res, 1));
    },
    close() {
      console.log("sink close");
    },
  },
  new CountQueuingStrategy({ highWaterMark: 2 }),
);
const w = ws.getWriter();
console.log("locked", ws.locked, w.desiredSize);
w.write("a").then(() => console.log("a done"));
console.log("after a", w.desiredSize);
w.write("b").then(() => console.log("b done"));
console.log("after b", w.desiredSize);
w.ready.then(() => console.log("ready after b", w.desiredSize));
w.write("c").then(() => console.log("c done", w.desiredSize));
console.log("after c", w.desiredSize);
w.close().then(() => console.log("closed", w.desiredSize));
w.closed.then(() => console.log("writer closed"));
const sized = new WritableStream(
  {
    write(chunk: any) {
      console.log("sized write", chunk);
    },
  },
  { highWaterMark: 6, size: (chunk: any) => chunk.length },
);
const sw = sized.getWriter();
sw.write("abcd");
console.log("sized", sw.desiredSize);
sw.write("ef");
console.log("sized", sw.desiredSize);
sw.ready.then(() => console.log("sized ready", sw.desiredSize));

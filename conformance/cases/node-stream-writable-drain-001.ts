// a Writable whose writes complete later: `write` answers false once
// the buffered length reaches the high-water mark, `drain` follows,
// and `end` runs `final` before `finish` and `close`
import { Writable } from "node:stream";

const sink: string[] = [];
const w = new Writable({
  highWaterMark: 3,
  objectMode: true,
  write(chunk: any, enc: any, cb: (err?: any) => void): void {
    queueMicrotask((): void => {
      sink.push(String(chunk));
      cb();
    });
  },
  final(cb: (err?: any) => void): void {
    console.log("final", sink.join(""));
    cb();
  },
});
w.on("drain", (): void => {
  console.log("drain", w.writableLength, w.writableNeedDrain);
  w.write("D", (err: any): void => {
    console.log("cb D", err);
  });
  w.end("E", (): void => {
    console.log("end cb");
  });
  console.log("after end", w.writable, w.writableEnded, w.writableFinished);
});
w.on("finish", (): void => {
  console.log("finish", sink.join(""), w.writableFinished);
});
w.on("close", (): void => {
  console.log("close", w.destroyed);
  late();
});
console.log(w.write("A"), w.write("B"), w.write("C"));
console.log("length", w.writableLength, w.writableNeedDrain, w.writableHighWaterMark);

// writing after end fails through the callback and an error event
function late(): void {
  const v = new Writable({
    write(chunk: any, enc: any, cb: (err?: any) => void): void {
      console.log("v write", String(chunk), enc);
      cb();
    },
  });
  v.on("error", (e: any): void => {
    console.log("error event", e.code, e.message);
  });
  v.on("close", (): void => {
    console.log("v close");
  });
  v.write("hi");
  v.end();
  v.write("late", (err: any): void => {
    console.log("late cb", err.code);
  });
}

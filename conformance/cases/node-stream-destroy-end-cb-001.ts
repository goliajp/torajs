// destroying a Writable whose `_final` never called back still runs
// the `end` callback, with ERR_STREAM_DESTROYED, before `close`
import { Writable } from "node:stream";

const w = new Writable({
  write(c: any, enc: any, cb: (err?: any) => void): void {
    cb();
  },
  final(cb: (err?: any) => void): void {
    console.log("final called");
  },
});
w.on("close", (): void => {
  console.log("close");
});
w.on("finish", (): void => {
  console.log("finish");
});
w.end("a", (err: any): void => {
  console.log("end cb", err.code, err.message);
});
console.log("ended", w.writableEnded, w.writableFinished);
w.destroy();
console.log("destroyed", w.destroyed);

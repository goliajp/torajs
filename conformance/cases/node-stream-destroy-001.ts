// destroy: with an error the stream emits `error` then `close`, without
// one only `close`; a custom destroy hook sees the error; `finished`
// reports premature close, errors and a clean end
import { Readable, Writable, finished } from "node:stream";

const a = new Readable({ read() {} });
a.on("error", (e: any): void => {
  console.log("a error", e.message);
});
a.on("close", (): void => {
  console.log("a close", a.destroyed, a.errored !== null);
});
finished(a, (err: any): void => {
  console.log("a finished", err.message);
});
a.destroy(new Error("broken"));
console.log("a destroyed", a.destroyed, a.readable);
a.destroy(new Error("again"));

const b = new Writable({
  write(c: any, e: any, cb: (err?: any) => void): void {
    cb();
  },
  destroy(err: any, cb: (err?: any) => void): void {
    console.log("b hook", err);
    cb(err);
  },
});
b.on("close", (): void => {
  console.log("b close");
});
finished(b, (err: any): void => {
  console.log("b finished", err.code, err.message);
});
b.destroy();
b.write("x", (err: any): void => {
  console.log("b write after destroy", err.code);
});
b.on("error", (e: any): void => {
  console.log("b error", e.code);
});

const c = new Readable({ objectMode: true, read() {} });
finished(c, (err: any): void => {
  console.log("c finished", err);
});
c.resume();
c.push("only");
c.push(null);

const d = new Writable({
  write(c: any, e: any, cb: (err?: any) => void): void {
    cb();
  },
});
const stop = finished(d, (err: any): void => {
  console.log("d finished (not expected)");
});
stop();
d.end("bye", (): void => {
  console.log("d end cb");
});

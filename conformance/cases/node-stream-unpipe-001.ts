// `unpipe` detaches one destination or all of them, each told by an
// `unpipe` event; with no destination left the source pauses, and a
// destination that closes or finishes unpipes itself
import { Readable, Writable } from "node:stream";

const src = new Readable({ objectMode: true, read() {} });
function sink(name: string, after: (c: any) => void): Writable {
  const w = new Writable({
    objectMode: true,
    write(c: any, enc: any, cb: (err?: any) => void): void {
      console.log(name, "got", c);
      cb();
      after(c);
    },
  });
  w.on("unpipe", (s: any): void => {
    console.log(name, "unpipe", s === src, src.readableFlowing);
  });
  return w;
}
const a = sink("a", (c: any): void => {});
const b = sink("b", (c: any): void => {
  src.unpipe(b);
  console.log("unpiped b", src.readableFlowing, src.isPaused());
  src.push(2);
  console.log("held", src.readableLength);
  closing();
});
src.pipe(a);
src.pipe(b);
console.log("piped", src.readableFlowing);
src.unpipe(a);
src.unpipe(a);
console.log("unpiped a", src.readableFlowing, src.listenerCount("data"));
src.push(1);

function closing(): void {
  const s = new Readable({ objectMode: true, read() {} });
  const c = new Writable({
    objectMode: true,
    write(x: any, enc: any, cb: (err?: any) => void): void {
      cb();
    },
  });
  s.pipe(c);
  c.on("close", (): void => {
    console.log("c close", s.readableFlowing, s.listenerCount("data"));
    finishing();
  });
  c.destroy();
}

function finishing(): void {
  const s = new Readable({ objectMode: true, read() {} });
  const d = new Writable({
    objectMode: true,
    write(x: any, enc: any, cb: (err?: any) => void): void {
      cb();
    },
  });
  s.pipe(d);
  d.on("finish", (): void => {
    console.log("d finish", s.listenerCount("data"));
  });
  d.end();
}

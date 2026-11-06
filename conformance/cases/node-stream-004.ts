// a Readable piped into two Writables waits for every destination it
// is waiting on to drain before it reads on, so the fast one keeps pace
// with the slow one
import { Readable, Writable } from "node:stream";
const log: string[] = [];
function later(hops: number, fn: () => void): void {
  if (hops === 0) fn();
  else queueMicrotask((): void => later(hops - 1, fn));
}
function mk(name: string, hops: number): Writable {
  return new Writable({
    objectMode: true,
    highWaterMark: 1,
    write(c: any, e: any, cb: () => void): void {
      log.push(name + c);
      later(hops, cb);
    },
  });
}
let n = 0;
const src = new Readable({
  objectMode: true,
  highWaterMark: 1,
  read(): void {
    n++;
    log.push("read" + n);
    src.push(n <= 4 ? n : null);
  },
});
const fast = mk("F", 1);
const slow = mk("S", 30);
fast.on("drain", (): void => {
  log.push("Fdrain");
});
slow.on("drain", (): void => {
  log.push("Sdrain");
});
src.pipe(fast);
src.pipe(slow);
let fin = 0;
const done = (): void => {
  if (++fin === 2) console.log(log.join(" "));
};
fast.on("finish", done);
slow.on("finish", done);

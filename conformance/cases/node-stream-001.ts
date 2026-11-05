// once a pipeline has finished, the listeners it added stay on every
// stream but the last readable one, which a clean finish detaches;
// `finished` leaves its listeners behind as well
import { Readable, Writable, PassThrough, pipeline, finished } from "node:stream";

function counts(tag: string, streams: any[]): void {
  const errors = streams.map((s: any): number => s.listenerCount("error"));
  const closes = streams.map((s: any): number => s.listenerCount("close"));
  console.log(tag, "error", errors.join(","), "close", closes.join(","));
}

function toSink(next: () => void): void {
  const src = Readable.from(["a", "b"]);
  const mid = new PassThrough({ objectMode: true });
  const out: string[] = [];
  const dst = new Writable({
    objectMode: true,
    write(c: any, e: any, cb: (err?: any) => void): void {
      out.push(c);
      cb();
    },
  });
  counts("sink before", [src, mid, dst]);
  pipeline(src, mid, dst, (err: any): void => {
    console.log("sink done", err, out.join(""));
    counts("sink after", [src, mid, dst]);
    console.log("sink end/finish", src.listenerCount("end"), mid.listenerCount("finish"), dst.listenerCount("finish"));
    next();
  });
}

function toReadable(next: () => void): void {
  const src = Readable.from(["c"]);
  const mid = new PassThrough({ objectMode: true });
  const last = new PassThrough({ objectMode: true });
  last.resume();
  pipeline(src, mid, last, (err: any): void => {
    console.log("readable done", err);
    counts("readable after", [src, mid, last]);
    console.log("readable end/finish", src.listenerCount("end"), mid.listenerCount("finish"), last.listenerCount("finish"));
    next();
  });
}

function eos(): void {
  const r = Readable.from(["q"]);
  finished(r, (err: any): void => {
    console.log("finished cb", err, r.listenerCount("error"), r.listenerCount("end"), r.listenerCount("close"));
  });
  r.resume();
}

toSink((): void => toReadable(eos));

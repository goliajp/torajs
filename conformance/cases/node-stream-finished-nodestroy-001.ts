// `finished` on a stream that is already done and will never close
// (autoDestroy: false) settles at once, and so does the promise form;
// one that already emitted an error answers that error
import { Readable, Writable, finished } from "node:stream";
import { finished as finishedP } from "node:stream/promises";

const w = new Writable({
  autoDestroy: false,
  write(c: any, enc: any, cb: (err?: any) => void): void {
    cb();
  },
});
w.on("finish", (): void => {
  console.log("finish", w.destroyed);
  finished(w, (err: any): void => {
    console.log("w finished", err);
    finishedP(w).then((): void => {
      console.log("w promise resolved");
      reading();
    });
  });
});
w.end("x");

function reading(): void {
  const r = new Readable({ autoDestroy: false, objectMode: true, read() {} });
  r.on("end", (): void => {
    console.log("end", r.destroyed);
    finished(r, (err: any): void => {
      console.log("r finished", err);
      failing();
    });
  });
  r.resume();
  r.push(null);
}

function failing(): void {
  const f = new Writable({
    autoDestroy: false,
    write(c: any, enc: any, cb: (err?: any) => void): void {
      cb(new Error("boom"));
    },
  });
  f.on("error", (e: any): void => {
    console.log("error", e.message, f.destroyed);
    finished(f, (err: any): void => {
      console.log("f finished", err.message);
      finishedP(f).then(
        (): void => {
          console.log("f resolved");
        },
        (e2: any): void => {
          console.log("f rejected", e2.message);
        },
      );
    });
  });
  f.write("y");
}

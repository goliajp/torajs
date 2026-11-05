// a chain of Transforms joined by `pipeline`: each chunk passes through
// every stage, `flush` adds a last chunk, and the callback runs once
// the last stream has finished
import { Readable, Writable, Transform, PassThrough, pipeline } from "node:stream";

const upper = new Transform({
  objectMode: true,
  transform(chunk: any, enc: any, cb: (err?: any, data?: any) => void): void {
    cb(null, String(chunk).toUpperCase());
  },
});

// a subclass pushes from `_transform` and answers its last chunk from `_flush`
class Numbered extends Transform {
  count = 0;
  constructor() {
    super({ objectMode: true });
  }
  _transform(chunk: any, enc: string, cb: (err?: any, data?: any) => void): void {
    this.count++;
    this.push(this.count + ":" + chunk);
    if (this.count === 2) this.push("(extra)");
    cb();
  }
  _flush(cb: (err?: any, data?: any) => void): void {
    cb(null, "total " + this.count);
  }
}
const numbered = new Numbered();

const out: string[] = [];
const sink = new Writable({
  objectMode: true,
  write(chunk: any, enc: any, cb: (err?: any) => void): void {
    out.push(chunk);
    cb();
  },
});
sink.on("finish", (): void => {
  console.log("sink finish");
});

const last = pipeline(
  Readable.from(["a", "b", "c"]),
  upper,
  new PassThrough({ objectMode: true }),
  numbered,
  sink,
  (err: any): void => {
    console.log("pipeline done", err);
    console.log(out.join(" | "));
    console.log(upper.destroyed, numbered.destroyed, sink.destroyed);
    piped();
  },
);
console.log("returns last", last === sink);

// `pipe` alone, through a PassThrough in byte mode
function piped(): void {
  const src = new Readable({ read() {} });
  const pass = new PassThrough();
  pass.setEncoding("utf8");
  let text = "";
  pass.on("data", (c: string): void => {
    text += c;
  });
  pass.on("end", (): void => {
    console.log("piped", JSON.stringify(text));
  });
  src.pipe(pass);
  src.push("one ");
  src.push("two");
  src.push(null);
}

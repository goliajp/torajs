// streams written as subclasses that override _read / _write /
// _transform / _flush, read with the `readable` event and `read()`
import { Readable, Writable, Transform } from "node:stream";

class Lines extends Readable {
  private rows: string[];
  constructor(rows: string[]) {
    super({ objectMode: true });
    this.rows = rows.slice();
  }
  _read(): void {
    const row = this.rows.shift();
    this.push(row === undefined ? null : row);
  }
}

class Csv extends Transform {
  private header: string[] | null = null;
  constructor() {
    super({ objectMode: true });
  }
  _transform(line: any, enc: string, cb: (err?: any, data?: any) => void): void {
    const cells = String(line).split(",");
    if (this.header === null) {
      this.header = cells;
      cb();
      return;
    }
    const row: { [k: string]: string } = {};
    for (let i = 0; i < cells.length; i++) row[this.header[i]] = cells[i];
    cb(null, row);
  }
  _flush(cb: (err?: any, data?: any) => void): void {
    this.push({ done: "yes" });
    cb();
  }
}

class Collect extends Writable {
  rows: any[] = [];
  constructor() {
    super({ objectMode: true });
  }
  _write(row: any, enc: string, cb: (err?: any) => void): void {
    this.rows.push(row);
    cb();
  }
}

const sink = new Collect();
sink.on("finish", (): void => {
  console.log(JSON.stringify(sink.rows));
  paused();
});
new Lines(["name,age", "ann,31", "bob,42"]).pipe(new Csv()).pipe(sink);

// paused mode: the `readable` event and a `read()` loop
function paused(): void {
  const r = new Lines(["x", "y", "z"]);
  r.on("readable", (): void => {
    let c: any;
    const got: string[] = [];
    while ((c = r.read()) !== null) got.push(c);
    console.log("readable", got.join(""), r.readableFlowing);
  });
  r.on("end", (): void => {
    console.log("end");
  });
}

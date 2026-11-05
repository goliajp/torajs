// a Duplex, and so a Transform or PassThrough, is `instanceof Writable`,
// while a subclass of Writable keeps the ordinary prototype check
import { Duplex, Writable, Readable, Transform, PassThrough, Stream } from "node:stream";

class MyWritable extends Writable {}
class MyDuplex extends Duplex {}

const d = new Duplex({
  read(): void {},
  write(c: any, e: any, cb: () => void): void {
    cb();
  },
});
const anyD: any = d;
console.log("duplex", d instanceof Duplex, d instanceof Readable, d instanceof Writable, anyD instanceof Writable);
console.log("transform", new Transform() instanceof Writable, new PassThrough() instanceof Writable);
console.log("readable", new Readable() instanceof Writable, new Readable() instanceof Stream);
console.log("writable", new Writable() instanceof Writable, new Writable() instanceof Duplex);
console.log("subclass", new MyWritable() instanceof Writable, new MyWritable() instanceof MyWritable);
console.log("not subclass", d instanceof MyWritable, new MyDuplex() instanceof MyWritable, new MyDuplex() instanceof Writable);
console.log("plain", ({}) instanceof Writable, ({ _writableState: {} }) instanceof Writable);

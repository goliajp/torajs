// a byte stream takes strings and Uint8Arrays only: `write(42)` throws
// ERR_INVALID_ARG_TYPE, `push(42)` fails the Readable with it; object
// mode takes any value
import { Readable, Writable } from "node:stream";

const w = new Writable({
  write(c: any, enc: any, cb: (err?: any) => void): void {
    console.log("write", typeof c, c instanceof Uint8Array, enc);
    cb();
  },
});
try {
  w.write(42);
  console.log("no throw");
} catch (e: any) {
  console.log("write 42", e.name, e.code, e instanceof TypeError);
}
w.write(new Uint8Array([1, 2]));

const o = new Writable({
  objectMode: true,
  write(c: any, enc: any, cb: (err?: any) => void): void {
    console.log("object write", c);
    cb();
  },
});
o.write(42);

const r = new Readable({ read() {} });
r.on("error", (e: any): void => {
  console.log("push error", e.name, e.code, e instanceof TypeError, r.destroyed);
});
r.on("close", (): void => {
  console.log("close");
});
console.log("push 42", r.push(42));

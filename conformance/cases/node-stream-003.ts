// a Duplex built with `readable: false` starts with its readable side
// ended, one built with `writable: false` with its writable side
// finished; each closes once the other side is done
import { Duplex } from "node:stream";

function show(tag: string, d: any): void {
  console.log(tag, "r", d.readable, d.readableEnded, d.readableLength, "w", d.writable, d.writableEnded, d.writableFinished, "destroyed", d.destroyed);
}

const a = new Duplex({
  readable: false,
  write(c: any, e: any, cb: () => void): void {
    console.log("a write", String(c));
    cb();
  },
});
show("a0", a);
a.on("end", (): void => console.log("a end"));
a.on("finish", (): void => console.log("a finish"));
a.on("close", (): void => {
  console.log("a close");
  show("a1", a);
});
a.write("x");
a.end();

const b = new Duplex({
  writable: false,
  objectMode: true,
  read(): void {},
});
show("b0", b);
b.on("end", (): void => console.log("b end"));
b.on("finish", (): void => console.log("b finish"));
b.on("close", (): void => {
  console.log("b close");
  show("b1", b);
});
b.on("data", (c: any): void => console.log("b data", String(c)));
b.push("y");
b.push(null);
b.write("z", (err: any): void => console.log("b write cb", err.code));
b.on("error", (err: any): void => console.log("b error", err.code));

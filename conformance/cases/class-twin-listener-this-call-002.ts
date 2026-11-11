// a method subscribes an arrow to another emitter, and the arrow calls
// methods on `this`; the speculative rewrite of the outer call holds the
// arrow too, so every copy of the method body must keep one copy of it
import { EventEmitter } from "node:events";

class Req extends EventEmitter {
  closed = 0;
  watch(): void {
    const res = new EventEmitter();
    res.on("end", () => {
      this.emit("close");
    });
    res.emit("end");
  }
  size(ev: string): void {
    const res = new EventEmitter();
    res.on("end", () => {
      console.log(this.listenerCount("close"));
    });
    res.emit("end");
  }
  count(tag: string): void {
    const res = new EventEmitter();
    res.on("end", () => {
      console.log(tag, this.listenerCount("close"));
    });
    res.emit("end");
  }
}

const q = new Req();
q.on("close", () => {
  q.closed++;
  console.log("close", q.closed);
});
q.watch();
q.watch();
q.size("x");
q.count("listeners");
const loose: any = q;
loose.count("through any");
const other = new EventEmitter();
other.on("close", () => console.log("other close"));
other.on("close", () => {});
Req.prototype.count.call(other, "foreign");
Req.prototype.watch.call(other);

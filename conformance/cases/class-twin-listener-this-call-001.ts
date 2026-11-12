// a method subscribes an arrow to another emitter, and the arrow calls a
// method on `this`; the speculative rewrite of the outer call holds the
// arrow too, so a copy of the method body must keep one copy of it
import { EventEmitter } from "node:events";

class Req extends EventEmitter {
  size(ev: string): void {
    const res = new EventEmitter();
    res.on("end", () => {
      console.log(ev, this.listenerCount("close"));
    });
    res.emit("end");
  }
}

const q = new Req();
q.on("close", () => {});
q.size("one listener");
q.on("close", () => {});
q.size("two listeners");

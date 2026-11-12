// the module's `once` hands its call on to `on` in tail position; a
// subclass whose `on` comes back through `once` runs a recursion that
// passes through that tail call on every round
import { EventEmitter } from "node:events";

class Deep extends EventEmitter {
  left = 0;
  rounds = 0;
  on(type: string | symbol, listener: (...args: any[]) => void): this {
    if (this.left === 0) return super.on(type, listener);
    this.left = this.left - 1;
    this.rounds = this.rounds + 1;
    return this.once(type, listener);
  }
}

const d = new Deep();
let seen = 0;
const f = (): void => {
  seen = seen + 1;
};
d.left = 20000;
const back = d.on("x", f);
console.log(back === d, d.rounds, d.left, d.listenerCount("x"));
d.left = 2;
d.once("y", f);
console.log(d.rounds, d.listenerCount("y"));
d.emit("y");
d.emit("y");
console.log(seen, d.listenerCount("y"));

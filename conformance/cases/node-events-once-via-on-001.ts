// `once` registers its wrapper through `on`, so a subclass that
// overrides `on` sees it; `prependOnceListener` does not go through `on`
import { EventEmitter } from "node:events";

class Logged extends EventEmitter {
  on(type: string | symbol, listener: (...args: any[]) => void): this {
    console.log("on", String(type), this.listenerCount(type));
    return super.on(type, listener);
  }
}
const e = new Logged();
console.log(e.once("x", (v: number): void => {
  console.log("x fired", v);
}) === e);
e.prependOnceListener("x", (v: number): void => {
  console.log("first", v);
});
e.emit("x", 1);
e.emit("x", 2);
console.log("x left", e.listenerCount("x"));

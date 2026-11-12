// a subclass's `emit` override is what the module's own calls reach:
// the newListener and removeListener announcements, the errorMonitor
// relay and `once`'s wrapper all go through the instance's emit, as does a call through
// a receiver typed as the base class
//
// the expected output is Node's: Node's emit relays an "error" to
// errorMonitor listeners with `this.emit(errorMonitor, ...)`, so the
// override logs "monitor"; bun 1.4.4 relays without going through the
// instance's emit and its log lacks that entry
import { EventEmitter, errorMonitor } from "node:events";

class Logged extends EventEmitter {
  log: string[] = [];
  emit(type: string | symbol, ...args: any[]): boolean {
    this.log.push(typeof type === "symbol" ? "monitor" : type);
    return super.emit(type, ...args);
  }
}

const l = new Logged();
l.on("newListener", (t: string | symbol): void => {
  console.log("newListener", typeof t === "symbol" ? "monitor" : t);
});
l.on("data", (x: number): void => console.log("data", x));
l.on(errorMonitor, (e: Error): void => console.log("monitor", e.message));
l.on("error", (e: Error): void => console.log("error", e.message));
l.once("ready", (): void => console.log("ready once"));
l.emit("data", 1);
l.emit("error", new Error("boom"));
l.emit("ready");
l.emit("ready");
const base: EventEmitter = l;
base.emit("data", 2);
console.log(l.log.join(","));

l.on("removeListener", (t: string | symbol): void => {
  console.log("removeListener", typeof t === "symbol" ? "monitor" : t);
});
l.removeAllListeners("data");
console.log(l.log.join(","), l.listenerCount("data"));

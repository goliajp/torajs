// once runs a listener a single time; prependListener and
// prependOnceListener put a listener ahead of the others; a once
// listener reports the function it wraps
import { EventEmitter } from "node:events";

const e = new EventEmitter();
const log: string[] = [];
const a = (x: number): void => {
  log.push("a" + x);
};
const b = (x: number): void => {
  log.push("b" + x);
};
const c = (x: number): void => {
  log.push("c" + x);
};
const d = (x: number): void => {
  log.push("d" + x);
};

e.on("ev", a);
console.log(e.once("ev", b) === e);
e.prependListener("ev", c);
console.log(e.prependOnceListener("ev", d) === e);
console.log(e.listenerCount("ev"));
e.emit("ev", 1);
e.emit("ev", 2);
e.emit("ev", 3);
console.log(log.join(" "));
console.log(e.listenerCount("ev"));

// once that never fired: listeners() answers the function, rawListeners()
// the wrapper, which still carries it
e.once("w", a);
const raw = e.rawListeners("w")[0] as any;
console.log(e.listeners("w")[0] === a, raw === a, raw.listener === a, typeof raw);
console.log(e.listenerCount("w", a));
// calling the wrapper runs the listener and unregisters it
log.length = 0;
raw(9);
raw(10);
console.log(log.join(" "), e.listenerCount("w"));

// a once listener is removed by the function it wraps
e.once("r", b);
e.off("r", b);
console.log(e.emit("r", 0), e.listenerCount("r"));

// a once listener that emits its own event again does not run twice
let depth = 0;
e.once("re", (): void => {
  depth++;
  e.emit("re");
});
e.emit("re");
console.log(depth);

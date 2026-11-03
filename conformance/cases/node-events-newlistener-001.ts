// 'newListener' fires before a listener is added, with the event name
// and the function (a once listener's own function); 'removeListener'
// fires after one is removed
import { EventEmitter } from "node:events";

const e = new EventEmitter();
const log: string[] = [];
const a = (): void => {
  log.push("a");
};
const b = (): void => {
  log.push("b");
};

e.on("newListener", (name: any, fn: any): void => {
  log.push("new " + String(name) + " " + (fn === a ? "a" : fn === b ? "b" : "?") + " " + e.listenerCount(name));
  // a listener added from newListener lands ahead of the one being added
  if (name === "go" && fn === a) e.on("go", b);
});
e.on("go", a);
e.emit("go");
console.log(log.join(" | "));

log.length = 0;
e.once("one", a);
console.log(log.join(" | "));

log.length = 0;
const tag = Symbol("tag");
e.on(tag, b);
console.log(log.join(" | "), e.listenerCount(tag));

const r = new EventEmitter();
const removed: string[] = [];
r.on("removeListener", (name: any, fn: any): void => {
  removed.push(String(name) + " " + (fn === a ? "a" : fn === b ? "b" : "?") + " " + r.listenerCount(name));
});
r.on("x", a);
r.on("x", b);
r.once("y", a);
r.off("x", a);
r.emit("y");
r.off("x", b);
console.log(removed.join(" | "));
console.log(r.eventNames());

// off / removeListener drop the most recently added registration of a
// function; listeners added or removed while an event is dispatched do
// not change that dispatch; removeAllListeners clears one event or all
import { EventEmitter } from "node:events";

const e = new EventEmitter();
const log: string[] = [];
const a = (): void => {
  log.push("a");
};
const b = (): void => {
  log.push("b");
};

e.on("x", a);
e.on("x", b);
e.on("x", a);
console.log(e.off("x", a) === e, e.listenerCount("x"));
e.emit("x");
console.log(log.join(""));
console.log(e.removeListener("x", (): void => {}) === e, e.listenerCount("x"));
e.removeListener("nothing", a);
e.removeListener("x", a);
e.removeListener("x", b);
console.log(e.listenerCount("x"), e.eventNames().length, e.emit("x"));

// removing a later listener during dispatch: it still runs this time
log.length = 0;
const late = (): void => {
  log.push("late");
};
e.on("m", (): void => {
  log.push("early");
  e.off("m", late);
  e.on("m", (): void => {
    log.push("added");
  });
});
e.on("m", late);
e.emit("m");
console.log(log.join(" "));
log.length = 0;
e.emit("m");
console.log(log.join(" "));

// removeAllListeners(type) and removeAllListeners()
e.on("p", a);
e.on("q", b);
console.log(e.removeAllListeners("p") === e, e.listenerCount("p"), e.listenerCount("q"));
e.removeAllListeners("absent");
console.log(e.removeAllListeners() === e, e.eventNames().length);
console.log(e.emit("q"), e.emit("m"));

// removeAllListeners with a removeListener listener announces each
// removal, last-added first, and removeListener itself last
const r = new EventEmitter();
const named = (n: string): ((...args: any[]) => void) => (): void => {};
const f1 = named("f1");
const f2 = named("f2");
const f3 = named("f3");
r.on("one", f1);
r.on("one", f2);
r.on("two", f3);
const seen: string[] = [];
r.on("removeListener", (name: string, fn: any): void => {
  const which = fn === f1 ? "f1" : fn === f2 ? "f2" : fn === f3 ? "f3" : "other";
  seen.push(name + ":" + which);
});
r.removeAllListeners("one");
console.log(seen.join(" "));
seen.length = 0;
r.on("one", f1);
r.removeAllListeners();
console.log(seen.join(" "), r.eventNames().length);

// removeAllListeners() announces the events in own-key order: array
// indices, then strings in insertion order, then symbols
const o = new EventEmitter();
const order: string[] = [];
const g = (): void => {};
o.on(Symbol("s"), g);
o.on("b", g);
o.on("10", g);
o.on("a", g);
o.on("2", g);
o.on("removeListener", (name: any): void => {
  order.push(String(name));
});
o.removeAllListeners();
console.log(order.join(" "), o.eventNames().length);

// an explicit undefined names the event "undefined"; no argument clears all
const u = new EventEmitter();
u.on("undefined", g);
u.on("x", g);
u.removeAllListeners(undefined);
console.log(u.eventNames());
u.on("undefined", g);
u.removeAllListeners();
console.log(u.eventNames().length);

// on / addListener / emit: listeners run in registration order with the
// emitted arguments and the emitter as `this`; emit answers whether any
// listener ran; the query methods see every registration
import { EventEmitter } from "node:events";

const e = new EventEmitter();
const log: string[] = [];

function first(this: any, a: number, b: string): void {
  log.push("first " + a + " " + b + " " + (this === e));
}
const second = (...args: any[]): void => {
  log.push("second " + args.length);
};

console.log(e.on("data", first) === e, e.addListener("data", second) === e);
console.log(e.emit("data", 1, "x"), e.emit("none"));
console.log(log.join(" | "));

// the same function twice runs twice
e.on("data", first);
log.length = 0;
e.emit("data", 2, "y");
console.log(log.join(" | "));

console.log(e.listenerCount("data"), e.listenerCount("data", first), e.listenerCount("none"));
const ls = e.listeners("data");
console.log(ls.length, ls[0] === first, ls[1] === second, ls[2] === first);
const raw = e.rawListeners("data");
console.log(raw.length, raw[0] === first);
// the arrays returned are copies
ls.pop();
raw.pop();
console.log(e.listenerCount("data"));

// symbol event names
const tick = Symbol("tick");
let ticks = 0;
e.on(tick, (n: number): void => {
  ticks += n;
});
e.emit(tick, 5);
e.emit(tick, 7);
console.log(ticks, e.listenerCount(tick), e.emit(Symbol("tick")));

// eventNames: array-index names first, then other strings in insertion
// order, then symbols
const f = (): void => {};
e.on("b", f);
e.on("10", f);
e.on("2", f);
e.on("a", f);
console.log(e.eventNames());
console.log(new EventEmitter().eventNames().length);

// a null or undefined listener argument counts every listener; the
// static EventEmitter.listenerCount reads the emitter's count
console.log(e.listenerCount("data", null as any), e.listenerCount("data", undefined));
console.log(EventEmitter.listenerCount(e, "data"), EventEmitter.listenerCount(e, "none"));

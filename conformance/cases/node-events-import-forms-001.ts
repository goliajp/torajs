// `events` and `node:events` name one module; its default export is the
// EventEmitter class, also reachable as a named export, as a namespace
// member and as EventEmitter.EventEmitter
import EventEmitter from "node:events";
import { EventEmitter as Named } from "events";
import * as events from "node:events";
import Plain from "events";

console.log(EventEmitter === Named, Plain === Named, events.EventEmitter === Named, events.default === Named);
console.log(EventEmitter.EventEmitter === EventEmitter);
const e = new events.EventEmitter();
let got = 0;
e.on("n", (v: number): void => {
  got = v;
});
console.log(e.emit("n", 3), got, e instanceof EventEmitter);
console.log(events.listenerCount(e, "n"), events.getEventListeners(e, "n").length);
console.log(typeof EventEmitter, typeof events.errorMonitor);
// the class statics are one value through every binding
EventEmitter.defaultMaxListeners = 7;
console.log(Named.defaultMaxListeners, events.EventEmitter.defaultMaxListeners, new Plain().getMaxListeners());
Named.defaultMaxListeners = 10;
console.log(EventEmitter.defaultMaxListeners, e.getMaxListeners(), Plain.errorMonitor === events.errorMonitor);

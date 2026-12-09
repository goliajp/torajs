import { EventEmitter } from "node:events";
function __dispatch_probe(e: EventEmitter): number { return e.listenerCount("x"); }
console.log(__dispatch_probe(new EventEmitter()));

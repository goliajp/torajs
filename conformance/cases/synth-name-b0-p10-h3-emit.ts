class Logger { emit(a: number, b: number, c: number): number { return a + b + c; } }
import { EventEmitter } from "node:events";
function __dispatch_emit(e: EventEmitter, n: number): number { return n; }
console.log(__dispatch_emit(new EventEmitter(), 7), new Logger().emit(1, 2, 3));

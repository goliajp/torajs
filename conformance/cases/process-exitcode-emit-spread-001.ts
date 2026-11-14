// exit-code: 1
// `process.exitCode` in a program that also has a class method named
// `emit` forwarding its rest arguments with a spread (node:events'
// EventEmitter, which node:http brings, is one): the process object's
// own `emit` makes the name one of several classes', and the call goes
// by name with its run-time argument list.
import http from "node:http";
import { EventEmitter } from "node:events";

class Relay {
  emit(type: string, ...args: any[]): boolean {
    if (type === "error") this.emit("monitor", ...args);
    console.log("relay", type, args.length, args.join("/"));
    return true;
  }
}
new Relay().emit("error", 1, 2);
new Relay().emit("plain");

const e = new EventEmitter();
e.on("a", (x: number, y: string) => console.log("a", x, y));
console.log(e.emit("a", 1, "b"), e.emit("none"));

console.log(typeof http, typeof http.createServer);
process.exitCode = 1;
console.log(process.exitCode);

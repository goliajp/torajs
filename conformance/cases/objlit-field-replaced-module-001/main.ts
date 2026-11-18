// An emitter made by a factory in another module; its user swaps the
// listener table wholesale, and the methods read the new one.
import { createEmitter } from "./lib.ts";

const seen: string[] = [];
const emitter: any = createEmitter();
const unbind = emitter.on("tick", (v: number) => seen.push("a" + v));
emitter.emit("tick", 1);
emitter.events = { tick: [(v: number) => seen.push("b" + v)] };
emitter.emit("tick", 2);
unbind();
emitter.emit("tick", 3);
emitter.events = {};
emitter.emit("tick", 4);
emitter.on("tick", (v: number) => seen.push("c" + v));
emitter.emit("tick", 5);
console.log(seen.join(" "));

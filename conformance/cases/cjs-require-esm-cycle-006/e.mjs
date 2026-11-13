import { EventEmitter } from "node:events";
const em = new EventEmitter();
em.on("ping", (n) => console.log("e got", n));
em.emit("ping", 1);
export const v = em.listenerCount("ping");

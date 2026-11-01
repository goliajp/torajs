import { log } from "./log.ts";
import "./dep.ts";

log.push("tla start");
await Promise.resolve(0);
log.push("tla end");

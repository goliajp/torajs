import { log } from "./log.ts";

Promise.resolve(0).then(() => log("tla job"));
log("tla before");
await Promise.resolve(0);
log("tla after");

import { log } from "./log.ts";
import { y } from "./leaf.ts";

log.push("outer");

export const z = y + 1;

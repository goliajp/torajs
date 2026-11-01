import { log } from "./log.ts";

log.push("y");
if (log.length > 0) throw new Error("boom");
export const v = 3;

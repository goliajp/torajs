import { log } from "./log.ts";

log.push("bad");
if (log.length > 0) {
  throw new RangeError("bad");
}

export const w = 0;
export let n = 1;

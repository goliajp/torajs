import defer * as x from "./x.ts";
import { log } from "./log.ts";

log.push("holder2");
export function get(): number {
  return x.w;
}

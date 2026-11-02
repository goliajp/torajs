import { w } from "./w.ts";
import { log } from "./log.ts";

log.push("holder " + w());
export function get(): number {
  return w();
}

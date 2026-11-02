import defer * as y from "./y.ts";
import { log } from "./log.ts";

log.push("holder2");
export function get(): number {
  return y.v;
}

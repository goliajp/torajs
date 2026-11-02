import defer * as x from "./x.ts";
import { log } from "./log.ts";

log.push("holder");
export function get(): number {
  return x.w;
}
const keep = () => x.w + 1;
export const later = () => keep();

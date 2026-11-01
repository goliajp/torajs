import { u } from "./u.ts";
import { log } from "./log.ts";

log.push("c " + u());
export function v(): number {
  return u() + 1;
}

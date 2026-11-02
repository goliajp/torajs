import * as ns from "./a.ts";
import { log } from "./log.ts";

export function probe() {
  try {
    return "read " + ns.x;
  } catch (e: any) {
    return e.name;
  }
}
log.push(probe());

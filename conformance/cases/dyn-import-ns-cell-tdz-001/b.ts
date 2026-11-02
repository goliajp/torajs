import * as ns from "./a.ts";
import { log } from "./log.ts";

try {
  log.push("read " + ns.x);
} catch (e: any) {
  log.push(e.name);
}
export const y = 2;

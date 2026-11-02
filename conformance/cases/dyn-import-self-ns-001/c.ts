import * as self from "./c.ts";
import { log } from "./log.ts";

export const n = 4;
export function f() {
  return 1;
}
log.push(Object.keys(self).join() + " " + self.n);

import * as self from "./a.ts";
import { nope } from "./x.ts";

export function f() {
  return Object.keys(self).join() + nope;
}

import { clsx } from "./a.ts";
export function ready() {
  return "yes";
}
try {
  console.log("b clsx", clsx());
} catch (e) {
  console.log("b clsx threw", e instanceof ReferenceError);
}

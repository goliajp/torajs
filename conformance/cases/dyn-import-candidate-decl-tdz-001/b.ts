import { read } from "./a.ts";
export function ready() { return "yes"; }
try {
  console.log("b read", read());
} catch (e) {
  console.log("b read threw", e instanceof ReferenceError);
}

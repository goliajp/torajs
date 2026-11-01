import { kind } from "./a.ts";
export function ready() { return "yes"; }
try {
  console.log("b kind", kind());
} catch (e) {
  console.log("b kind threw", e instanceof ReferenceError);
}

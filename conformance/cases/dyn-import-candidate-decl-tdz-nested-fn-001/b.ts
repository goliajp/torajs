import { outer } from "./a.ts";
export function ready() { return "yes"; }
try {
  console.log("b outer", outer());
} catch (e) {
  console.log("b outer threw", e instanceof ReferenceError);
}

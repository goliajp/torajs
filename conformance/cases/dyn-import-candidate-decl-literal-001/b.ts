import { get } from "./a.ts";
export function ready() { return "yes"; }
try {
  console.log("b get", get());
} catch (e) {
  console.log("b get threw", e instanceof ReferenceError);
}

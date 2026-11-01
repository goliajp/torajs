import { pick } from "./a.ts";
export function ready() { return "yes"; }
try {
  console.log("b pick", pick());
} catch (e) {
  console.log("b pick threw", e instanceof ReferenceError);
}
console.log("b pick 1", pick(1));

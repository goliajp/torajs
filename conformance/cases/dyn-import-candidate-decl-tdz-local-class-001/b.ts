import { cls } from "./a.ts";
export function ready() {
  return "yes";
}
try {
  console.log("b cls", cls());
} catch (e) {
  console.log("b cls threw", e instanceof ReferenceError);
}

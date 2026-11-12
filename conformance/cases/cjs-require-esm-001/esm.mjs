import { d } from "./dep.ts";
console.log("esm body", d);
export const x = 1;
export default "dflt";
export function g() {
  return 2;
}

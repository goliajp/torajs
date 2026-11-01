import { ready } from "./b.ts";
console.log("a body", ready());
export let x = 10;
export function clsx() {
  const Q = class {
    m() {
      return x + 1;
    }
  };
  return new Q().m();
}

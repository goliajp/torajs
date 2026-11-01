import { ready } from "./b.ts";
console.log("a body", ready());
export let x = 10;
export function cls() {
  class Q {
    m() {
      return x;
    }
  }
  return new Q().m();
}

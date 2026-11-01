import { ready } from "./b.ts";
console.log("a body", ready());
export let v = 12;
export function outer() {
  function inner() {
    return v + 1;
  }
  return inner();
}

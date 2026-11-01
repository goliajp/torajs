import { ready } from "./b.ts";
console.log("a body", ready());
export let x = 10;
export const K = 41;
export function* gen() {
  yield x;
}
export function* genK() {
  yield 1;
  yield K;
}

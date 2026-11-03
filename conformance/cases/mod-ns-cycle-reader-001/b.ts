// b runs before a, but a's namespace object is bound when b's module
// environment is initialized; a's function is initialized then too,
// while a's `let` is still in its dead zone
import * as a from "./a.ts";

console.log(typeof a, typeof a.f, a.f());
try {
  console.log(a.k);
} catch (e) {
  console.log((e as Error).name);
}
export function g() {
  return a.k;
}

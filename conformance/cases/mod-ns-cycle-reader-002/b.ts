// b runs first; c, which a re-exports, runs between b and a
import * as a from "./a.ts";

console.log(typeof a.cf, a.cf());
for (const read of [() => a.cv, () => a.k]) {
  try {
    console.log(read());
  } catch (e) {
    console.log((e as Error).name);
  }
}
export function g() {
  return [a.cv, a.k, a.readK(), a.cf()].join(" ");
}

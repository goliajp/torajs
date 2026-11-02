// the entry reads its own `x` through its own namespace from a frame
// that declares an `x` of its own: before `export let x` runs the read
// is a ReferenceError, after it the export's value
import * as ns from "./main.ts";

function g(x: number): string {
  try {
    return "" + (ns.x + x * 0);
  } catch (e: any) {
    return e.name;
  }
}
console.log(g(0));
export let x = 1;
console.log(g(0));

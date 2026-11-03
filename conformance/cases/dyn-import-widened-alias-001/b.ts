import * as ns from "./a.ts";

// the catch arm stores an `any` value into `r`, so `msg` copies a
// binding whose type its initializer no longer tells
let r = "";
function set() {
  try {
    r = "read " + ns.x;
  } catch (e: any) {
    r = e.name;
  }
}
set();
export const msg = r;

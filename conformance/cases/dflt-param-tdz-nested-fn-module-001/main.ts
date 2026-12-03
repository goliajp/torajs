// The default that reads a later parameter sits in an imported module,
// on a function declared inside another function; the entry file
// writes no parameter default of its own. The read throws a
// ReferenceError when the default is evaluated (§10.2.11).
import { outer } from "./lib.ts";

console.log(outer(4));
try {
  outer();
} catch (e) {
  console.log(e instanceof ReferenceError, (e as Error).message);
}

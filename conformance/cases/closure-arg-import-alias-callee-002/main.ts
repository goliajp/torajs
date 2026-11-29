// the library's top-level `op` is not imported: it reaches the flat
// program under its own name, beside this module's local `op`
import { run } from "./lib.ts";
type F = (x: number) => number;
function pick(): (n: number, f: F) => number { return (n, f) => f(n); }
function user() {
  const op = pick();
  return op(1, (x) => x + 1);
}
console.log(user(), run());

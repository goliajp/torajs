// The same write when the library's function shares its name with the
// entry's own declaration instead of a builtin: the two live in
// separate module environments (§9.1.1.5), so the library's write
// reaches its own binding and leaves the entry's `foo` alone.
import * as L from "./shadow-builtin-lib-reassign-004-lib";
function foo() {
  return "entry";
}
console.log(L.foo(1), foo());
L.swap();
console.log(L.foo(2), foo());

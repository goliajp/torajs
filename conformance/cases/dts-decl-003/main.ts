// tsc checks no call in a JavaScript module, whatever its declaration
// file says: the package's own calls, and another JavaScript module's,
// run as the module wrote them.
import { hello, inner, one } from "pkg";
import { other } from "./other.js";

console.log(hello());
console.log(one(), inner());
console.log(other());

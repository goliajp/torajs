// the module with the let K lands first, so the class K of the other
// module is the one renamed; its class expression's K stays the class
import { report2 } from "./u.ts";
import { report } from "./t.ts";
console.log(report() + ", " + report2());

// A rest-parameter JavaScript function declared with one number
// parameter, called inside a callback and with an argument cast to
// any: both calls pass as tsc passes them.
import { f } from "pkg";
import { s } from "./sub/s.ts";

console.log(f(0), s());

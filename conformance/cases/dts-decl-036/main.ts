// A JavaScript module beside its declaration file, its functions
// taking rest parameters, one after a fixed parameter: calls short of
// the declared parameters, and up to them, pass as written.
import { f, g } from "./lib.js";

console.log(f(1), g(1), g(1, 2));

// a module that declares a `var` twice binds it once: the second
// declaration assigns its initializer where it stands, whatever type
// it holds, and one without an initializer changes nothing
import { a, b, early, late } from "./lib.js";
import { t } from "./typed.ts";
console.log(a, b, early, late, t);

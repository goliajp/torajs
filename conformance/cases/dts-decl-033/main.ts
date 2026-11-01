// A package function whose JavaScript takes a rest parameter, typed by
// two alike declaration files: a call with no argument and a call with
// one are held to the declared optional parameter as written.
import { f } from "pkg";
import { s } from "./sub/s.ts";

console.log(f(1), s());

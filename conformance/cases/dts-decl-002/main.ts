// A declaration file this compiler does not read in full is read as
// absent: the package compiles and runs as it does without one.
import { count, greet } from "pkg";

console.log(greet("tr"), count + 1);

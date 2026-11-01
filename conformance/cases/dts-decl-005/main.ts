// A package whose "exports" name its declaration files under a
// "types" condition: at the root, through a "*" pattern, nested under
// "import", and beside a plain JavaScript target. The declared types
// check the calls; the values are the package's own.
import { count, greet } from "pkg";
import { add } from "pkg/feat/math";
import { shout } from "pkg/nested";
import { twice } from "pkg/plain";

console.log(greet("tr"), count + 1);
console.log(add(2, 3), shout("hi"), twice(21));

// Types named only through @types packages: @types/pkg for a package
// that ships none, @types/scope__lib for a scoped one, and, for the
// importer in sub/, the nearer sub/node_modules/@types/pkg. tsc
// accepts the program.
import type { Name } from "pkg";
import type { Area } from "@scope/lib";
import { greet } from "pkg";
import { area } from "@scope/lib";
import { label } from "./sub/helper";

const s: Name = greet("tr");
const a: Area = area(3, 4);
console.log(s, a, label());

// Packages that ship no declaration file, typed by their @types
// packages: the main entry and a subpath of one, and a scoped package
// (@types/scope__lib). The declared types check the calls; the values
// are the packages' own.
import { area } from "@scope/lib";
import { count, greet } from "pkg";
import { pad } from "pkg/util";

console.log(greet("tr"), count + 1);
console.log(pad("7", 3), area(3, 4));

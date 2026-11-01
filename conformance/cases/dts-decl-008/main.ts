// An importer in sub/ of a package typed by @types in two places: tsc
// looks from the importer up and reads sub/node_modules/@types/pkg
// (x: number), not node_modules/@types/pkg (x: string) beside the
// package, and accepts the program.
import { g } from "./sub/helper";

console.log(g());

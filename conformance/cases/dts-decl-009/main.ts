// An importer in app/ of a package app/node_modules/pkg that ships no
// declaration: tsc looks from the importer up and, a level higher,
// reads node_modules/pkg/index.d.ts (x: number) before
// node_modules/@types/pkg (x: string), and accepts the program; the
// runtime runs app/node_modules/pkg.
import { g } from "./app/helper";

console.log(g());

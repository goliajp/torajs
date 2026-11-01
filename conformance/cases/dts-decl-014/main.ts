// Two importers of one package that tsc reads with different files:
// for sub/helper the nearer sub/node_modules/@types/pkg (T = string,
// x: string), for ./x the package's own index.d.ts (T = number,
// x: number). tsc accepts the program. Read apart, the module holds
// no call to either file, and keeps only the types both files declare
// alike (U); T, declared differently, is taken from neither file.
import { h } from "./sub/helper";
import { k } from "./x";

console.log(h(), k());

// A JavaScript package typed by its declaration file: the package's
// "types", a sibling .d.ts in another package, and one beside a
// relative import. The declared types check the calls; the values are
// the modules' own.
import type { Options } from "pkg";
import { answer, bump, counter, first, greet, parse, shape, times } from "pkg";
import { twice } from "pkg2";
import { label } from "./local.js";

const o: Options = { loud: true };
const s = greet("tr");
console.log(s, s.length, s.toUpperCase());
console.log(answer + 1, times(6, 7));
console.log(bump(), bump(), counter);
console.log(first([3, 4]));
const sh = shape(3, 4);
console.log(sh.w, sh.h, sh.area);
console.log(twice(21), label("x"), o.loud);
const v = parse("41");
const n: number = parse("1");
console.log(v + 1, n * 2);
const g = greet;
console.log(g("again"));

// an imported TypeScript module's annotations are positions in its own
// text: the entry's function source (§20.2.3.5 Function.prototype.toString)
// erases only the entry's own annotations
import { twice } from "./lib.ts";

function units(s: string): string {
  return s + twice(1);
}
console.log(units.toString());
console.log(units("x"));

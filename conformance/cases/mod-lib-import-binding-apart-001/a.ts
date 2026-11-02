// a and b bind the same names from different modules: each module has
// its own environment, so the two bindings never meet
import d, { v, f } from "./p.ts";
export const fromA = [d, v, f()].join(" ");
export { v };

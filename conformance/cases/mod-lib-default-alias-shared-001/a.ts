// a and b both bind p's default as `d`: one module, one default binding
import d, { f } from "./p.ts";
export const ra = f() + d;

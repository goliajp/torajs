// a and b bind p's default as `d`, a spelling the entry also declares
import d, { f } from "./p.ts";
export const ra = f() + d;

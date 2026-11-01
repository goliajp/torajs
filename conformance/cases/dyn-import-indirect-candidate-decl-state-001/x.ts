import { cfg } from "./cfg.ts";
export function f() { return 1; }
if (cfg.done) console.log("x ran after c1 decl");

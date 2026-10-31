import { cfg } from "./cfg.ts";
cfg.n = 0;
import("./c1.ts").then(() => console.log("done"));
if (process.argv.length > 100) { import("./c2.ts"); import("./c3.ts"); }

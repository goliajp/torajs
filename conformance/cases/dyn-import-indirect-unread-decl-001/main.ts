// a declaration of a module below an import() target that nothing
// reads does not initialize before the import
import { cfg } from "./cfg.ts";
console.log("start");
cfg.x = { v: 1 };
import("./a.ts").then(() => console.log("done"));

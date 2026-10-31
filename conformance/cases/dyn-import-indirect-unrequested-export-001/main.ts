// an export nobody requests, of a module only an import() reaches,
// is not initialized at program start: its initializer reads state
// the entry sets up before the import
import { cfg } from "./cfg.ts";
console.log("start");
cfg.x = { v: 1 };
import("./a.ts").then(() => console.log("done"));

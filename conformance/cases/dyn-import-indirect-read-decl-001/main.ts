// a module below an import() target whose body reads its own
// declaration, that reads state the entry sets before the import
import { cfg } from "./cfg.ts";
console.log("start");
cfg.x = { v: 1 };
import("./a.ts").then(() => console.log("done"));

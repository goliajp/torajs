// One module walked by several requests (a named import, a namespace
// import, another module's import, a later named import) still has one
// import.meta object; a different module has its own
import { meta } from "./lib.ts";
import * as ns from "./lib.ts";
import { viaOther, ownMeta } from "./other.ts";
import { libFile } from "./lib.ts";

console.log(meta === ns.meta, meta === ns.getMeta(), meta === viaOther());
console.log(ns.libFile, libFile, meta.file);
console.log(ownMeta() === meta, ownMeta().file, ownMeta() === ownMeta());
console.log(meta === import.meta, import.meta.file);
meta.mark = 7;
console.log(ns.getMeta().mark, viaOther().mark, ownMeta().mark);

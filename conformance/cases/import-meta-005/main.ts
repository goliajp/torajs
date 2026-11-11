// A module reached both by a static request and by import(), and one
// only import() reaches, each keep one import.meta object across every
// walk and every evaluation of import()
import { meta, getMeta } from "./lib.ts";

async function main() {
  const ns: any = await import("./lib.ts");
  const d1: any = await import("./dyn.ts");
  const d2: any = await import("./dyn.ts");
  console.log(ns.meta === meta, ns.getMeta() === getMeta(), meta.file);
  console.log(d1 === d2, d1.meta === d2.own(), d1.own() === d2.meta);
  console.log(d1.meta.file, d1.meta.main, d1.lib() === meta, d1.meta === meta);
  console.log(import.meta.file, import.meta.main, import.meta === meta);
  d1.meta.seen = 1;
  console.log(d2.own().seen, getMeta().seen);
}

main();

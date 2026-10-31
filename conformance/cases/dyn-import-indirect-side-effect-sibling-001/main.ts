// a module one import() target imports for its side effects sets state
// a later import() target's declaration reads
import("./c1.ts")
  .then(() => import("./c2.ts"))
  .then((m: any) => console.log("v", m.v));

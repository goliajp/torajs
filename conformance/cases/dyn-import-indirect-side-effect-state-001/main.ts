// a module an import() target imports for its side effects sets state
// the target's declaration then reads
import("./c.ts").then((m: any) => console.log("v", m.v));

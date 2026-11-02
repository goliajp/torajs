// an import() whose promise nobody handles still reports the module's
// rejection
//
// exit-code: 1
import("./c.ts");
console.log("sync end");

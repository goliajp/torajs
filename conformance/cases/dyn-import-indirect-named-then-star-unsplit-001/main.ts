// a module with a value declaration that one import() target imports
// by name and another re-exports with export *: importing only the
// second still runs its body
const early = false;
if (early) import("./a.ts").then(() => console.log("a done"));
import("./c.ts").then(() => console.log("done"));

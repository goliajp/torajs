// a module with only function declarations that an import() target
// re-exports with export *, and that a later import() target imports
// by name, runs its body once
import("./c.ts").then(() => import("./a.ts")).then(() => console.log("done"));

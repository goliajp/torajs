// a module an import() target imports for its side effects runs before
// the target's declarations
import("./c.ts").then(() => console.log("done"));

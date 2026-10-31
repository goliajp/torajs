// a module with only function declarations that an import() target
// imports by name, and that a later import() target imports for its
// side effects, runs its body once
const helper = "main";
import("./a.ts").then(() => import("./c.ts")).then(() => console.log("done", helper));

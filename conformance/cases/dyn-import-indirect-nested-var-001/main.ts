// a var inside a block of a module below an import() target binds in
// that module's scope, where its functions read it
import("./a.ts").then(() => console.log("done"));

// a module first imported for its side effects, unsplit, and then
// through a namespace import runs its body once
import("./c.ts").then(() => console.log("after"));

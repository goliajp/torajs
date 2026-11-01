// a module below an import() target whose body reads a binding of a
// declaration naming two bindings
import("./a.ts").then(() => console.log("done"));

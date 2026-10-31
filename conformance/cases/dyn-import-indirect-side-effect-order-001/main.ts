// a side-effect-only import below an import() target whose
// declaration initializer reads what an earlier statement did
import("./a.ts").then(() => console.log("done"));

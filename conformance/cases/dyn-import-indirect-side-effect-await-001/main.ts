// a side-effect-only import below an import() target, whose body
// holds a top-level await, still runs
import("./a.ts").then(() => console.log("done"));

// an import() target in a cycle with a module only it reaches: the
// module below runs first, then the target, each once
import("./a.ts")
  .then(() => import("./a.ts"))
  .then(() => console.log("done"));

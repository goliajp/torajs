// an import() target that another import() target requests runs its
// body once, below the one that requests it
import("./a.ts")
  .then(() => import("./b.ts"))
  .then(() => console.log("done"));
